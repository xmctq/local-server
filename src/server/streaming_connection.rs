// This module manages streaming HTTP connections, handling partial reads and proper parsing of HTTP requests.

use crate::http::{Headers, HttpRequest};
use mio::net::TcpStream;
use std::io::{self, Read, Write};
use std::net::SocketAddr;
use std::time::Instant;

/// State of HTTP request parsing for a streaming connection
#[derive(Debug, Clone, PartialEq)]
pub enum ConnectionState {
    ReadingHeaders,                         // "GET / HTTP/1.1\r\nHost: ..."
    ReadingBody { expected_length: usize }, // Content-Length: 1024 (read 1024 bytes)
    ReadingChunkedBody { current_chunk_size: Option<usize> }, // Transfer-Encoding: chunked (read chunks)
    RequestComplete, // Request fully parsed and ready to process
    Error(String),   // Something went wrong
}

/// Manages a streaming HTTP connection with proper parsing state
pub struct StreamingConnection {
    /// TCP stream for communication
    pub stream: TcpStream,
    /// Client address
    pub addr: SocketAddr,
    /// Buffer accumulating data from socket reads
    pub buffer: Vec<u8>,
    /// Current parsing state
    pub state: ConnectionState,
    /// Parsed headers (available once headers are complete)
    pub headers: Option<Headers>,
    /// Request line parts (method, uri, version)
    pub request_line: Option<(String, String, String)>,
    /// Accumulated body data
    pub body: Vec<u8>,
    /// Position in buffer where we've parsed up to
    pub parsed_position: usize,
    /// Connection creation time for timeout handling
    pub created_at: Instant,
    /// Number of requests handled on this connection
    pub requests_handled: u32,
}

impl StreamingConnection {
    pub fn new(stream: TcpStream, addr: SocketAddr) -> io::Result<Self> {
        Ok(Self {
            stream,
            addr,
            buffer: Vec::new(),
            state: ConnectionState::ReadingHeaders,
            headers: None,
            request_line: None,
            body: Vec::new(),
            parsed_position: 0,
            created_at: Instant::now(),
            requests_handled: 0,
        })
    }

    /// Try to read data from socket and parse HTTP request
    pub fn try_read(&mut self) -> io::Result<Option<HttpRequest>> {
        let mut total_bytes_read = 0;

        // Keep reading until WouldBlock to get all available data
        loop {
            let mut temp_buffer = [0u8; 4096];

            match self.stream.read(&mut temp_buffer) {
                Ok(0) => {
                    // Client closed connection - this is normal after sending response
                    return Err(io::Error::new(
                        io::ErrorKind::ConnectionAborted,
                        "Connection closed by client",
                    ));
                }
                Ok(n) => {
                    total_bytes_read += n;
                    let new_data = &temp_buffer[..n];
                    println!("DEBUG: Read {} bytes (total this call: {}), buffer total: {}, state: {:?}",
                        n, total_bytes_read, self.buffer.len() + n, self.state);

                    // If we're in ReadingBody state, show current progress
                    if let ConnectionState::ReadingBody { expected_length } = &self.state {
                        let body_so_far = self.buffer.len().saturating_sub(self.parsed_position);
                        println!("DEBUG: ReadingBody - need {} bytes, have {} bytes so far",
                                expected_length, body_so_far);
                    }

                    // Add data to buffer
                    self.buffer.extend_from_slice(new_data);

                    // Continue reading to get all available data
                    // Don't parse until we've read all available data
                }
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                    // No more data available right now - now we can try parsing
                    println!("DEBUG: WouldBlock reached, read {} total bytes this call", total_bytes_read);
                    break;
                }
                Err(e) => return Err(e),
            }
        }

        // If we read any data, try to parse it
        if total_bytes_read > 0 {
            // Try to parse with all the data we've accumulated
            match self.try_parse_request() {
                Ok(Some(request)) => {
                    self.requests_handled += 1;
                    println!("DEBUG: Request complete! Body size: {}", request.body.len());
                    return Ok(Some(request));
                }
                Ok(None) => {
                    // Need more data, continue
                    println!("DEBUG: Need more data, continuing...");
                    return Ok(None);
                }
                Err(parse_error) => {
                    // Parsing error, close connection
                    println!("DEBUG: Parse error: {}", parse_error);
                    return Err(io::Error::new(io::ErrorKind::InvalidData, parse_error));
                }
            }
        } else {
            // No data read
            return Ok(None);
        }
    }

    /// Try to parse request from current buffer without adding new data
    fn try_parse_request(&mut self) -> Result<Option<HttpRequest>, String> {
        println!("DEBUG: try_parse_request - buffer total: {}, current state: {:?}",
                self.buffer.len(), self.state);

        // Try to advance parsing based on current state
        loop {
            let old_state = self.state.clone();

            match self.state.clone() {
                ConnectionState::ReadingHeaders => {
                    if let Some(request) = self.try_parse_headers()? {
                        return Ok(Some(request));
                    }
                }
                ConnectionState::ReadingBody { expected_length } => {
                    if self.try_parse_body(expected_length)? {
                        return Ok(Some(self.build_request()?));
                    }
                }
                ConnectionState::ReadingChunkedBody { mut current_chunk_size } => {
                    if self.try_parse_chunked_body(&mut current_chunk_size)? {
                        return Ok(Some(self.build_request()?));
                    }
                    // Update the state with the new chunk size
                    self.state = ConnectionState::ReadingChunkedBody { current_chunk_size };
                }
                ConnectionState::RequestComplete => {
                    return Ok(Some(self.build_request()?));
                }
                ConnectionState::Error(err) => {
                    return Err(err);
                }
            }

            // If state didn't change, we need more data
            if old_state == self.state {
                break;
            }
        }

        Ok(None) // Need more data
    }

    /// Add new data from socket read and attempt to parse
    fn add_data(&mut self, data: &[u8]) -> Result<Option<HttpRequest>, String> {
        // Add new data to buffer
        self.buffer.extend_from_slice(data);

        println!("DEBUG: add_data - added {} bytes, buffer total: {}, current state: {:?}",
                data.len(), self.buffer.len(), self.state);

        // Use the same parsing logic as try_parse_request
        self.try_parse_request()
    }

    /// Try to parse headers from buffer
    fn try_parse_headers(&mut self) -> Result<Option<HttpRequest>, String> {
        let header_separator = b"\r\n\r\n";

        println!("DEBUG: try_parse_headers - buffer size: {}, parsed_position: {}",
                self.buffer.len(), self.parsed_position);

        // Debug: Show buffer content as string for inspection
        let buffer_str = String::from_utf8_lossy(&self.buffer);
        println!("DEBUG: buffer content: {:?}", buffer_str);

        // Look for end of headers
        let search_slice = &self.buffer[self.parsed_position..];
        println!("DEBUG: Searching for header separator in slice of length: {}", search_slice.len());

        if let Some(headers_end) =
            self.find_sequence(search_slice, header_separator)
        {
            let absolute_headers_end = self.parsed_position + headers_end;
            let headers_data = &self.buffer[self.parsed_position..absolute_headers_end];

            // Parse headers
            let headers_str =
                std::str::from_utf8(headers_data).map_err(|_| "Invalid UTF-8 in headers")?;

            let lines: Vec<&str> = headers_str.split("\r\n").collect();
            if lines.is_empty() {
                return Err("No request line found".to_string());
            }

            // Parse request line
            let request_parts: Vec<&str> = lines[0].split_whitespace().collect();
            if request_parts.len() != 3 {
                return Err("Malformed request line".to_string());
            }

            self.request_line = Some((
                request_parts[0].to_string(),
                request_parts[1].to_string(),
                request_parts[2].to_string(),
            ));

            // Parse headers
            let mut headers = Headers::new();
            for line in &lines[1..] {
                if let Some(colon_pos) = line.find(':') {
                    let key = line[..colon_pos].trim().to_string();
                    let value = line[colon_pos + 1..].trim().to_string();
                    headers.insert(key, value);
                }
            }

            self.headers = Some(headers.clone());
            self.parsed_position = absolute_headers_end + header_separator.len();

            // Determine next state based on headers
            if let Some(transfer_encoding) = headers.get("transfer-encoding") {
                if transfer_encoding.to_lowercase().contains("chunked") {
                    self.state = ConnectionState::ReadingChunkedBody {
                        current_chunk_size: None,
                    };
                    return Ok(None); // Continue reading chunks
                }
            }

            if let Some(content_length_str) = headers.get("content-length") {
                println!("DEBUG: Found Content-Length header: {}", content_length_str);
                let content_length: usize = content_length_str
                    .parse()
                    .map_err(|_| "Invalid Content-Length")?;

                println!("DEBUG: Parsed Content-Length: {}", content_length);

                // Apply reasonable body size limits
                const MAX_BODY_SIZE: usize = 10 * 1024 * 1024; // 10MB
                if content_length > MAX_BODY_SIZE {
                    self.state = ConnectionState::Error("Request body too large".to_string());
                    return Err("Request body too large".to_string());
                }

                if content_length == 0 {
                    // No body, request is complete
                    println!("DEBUG: No body (Content-Length: 0), request complete");
                    self.state = ConnectionState::RequestComplete;
                    return Ok(Some(self.build_request()?));
                } else {
                    println!("DEBUG: Setting state to ReadingBody with expected_length: {}", content_length);
                    self.state = ConnectionState::ReadingBody {
                        expected_length: content_length,
                    };
                    return Ok(None); // Continue reading body
                }
            }

            // No Content-Length or Transfer-Encoding, assume no body
            self.state = ConnectionState::RequestComplete;
            return Ok(Some(self.build_request()?));
        } else {
            println!("DEBUG: Header separator not found - need more data");
        }

        Ok(None) // Need more data for headers
    }

    /// Try to parse body with known Content-Length
    fn try_parse_body(&mut self, expected_length: usize) -> Result<bool, String> {
        let available_body = self.buffer.len() - self.parsed_position;

        println!("DEBUG: try_parse_body - need {} bytes, have {} bytes available",
                expected_length, available_body);

        if available_body >= expected_length {
            // We have enough data for the complete body
            let body_data =
                &self.buffer[self.parsed_position..self.parsed_position + expected_length];
            self.body = body_data.to_vec();
            self.parsed_position += expected_length;
            self.state = ConnectionState::RequestComplete;
            return Ok(true);
        }

        Ok(false) // Need more data
    }

    /// Try to parse chunked body
    fn try_parse_chunked_body(
        &mut self,
        current_chunk_size: &mut Option<usize>,
    ) -> Result<bool, String> {
        loop {
            if current_chunk_size.is_none() {
                // Need to read chunk size
                if let Some(chunk_size) = self.try_read_chunk_size()? {
                    if chunk_size == 0 {
                        // End of chunks, read trailing headers if any
                        self.skip_trailing_headers()?;
                        self.state = ConnectionState::RequestComplete;
                        return Ok(true);
                    }
                    *current_chunk_size = Some(chunk_size);
                } else {
                    return Ok(false); // Need more data
                }
            }

            if let Some(size) = current_chunk_size {
                // Read chunk data
                if self.try_read_chunk_data(*size)? {
                    *current_chunk_size = None; // Ready for next chunk
                } else {
                    return Ok(false); // Need more data
                }
            }
        }
    }

    /// Try to read chunk size line
    fn try_read_chunk_size(&mut self) -> Result<Option<usize>, String> {
        if let Some(crlf_pos) = self.find_sequence(&self.buffer[self.parsed_position..], b"\r\n") {
            let size_line = &self.buffer[self.parsed_position..self.parsed_position + crlf_pos];
            let size_str =
                std::str::from_utf8(size_line).map_err(|_| "Invalid chunk size encoding")?;

            // Parse hex chunk size (ignore extensions after semicolon)
            let size_part = size_str.split(';').next().unwrap_or(size_str);
            let chunk_size =
                usize::from_str_radix(size_part, 16).map_err(|_| "Invalid chunk size format")?;

            self.parsed_position += crlf_pos + 2; // Skip size line and CRLF
            return Ok(Some(chunk_size));
        }

        Ok(None) // Need more data
    }

    /// Try to read chunk data
    fn try_read_chunk_data(&mut self, chunk_size: usize) -> Result<bool, String> {
        let needed = chunk_size + 2; // chunk data + trailing CRLF
        let available = self.buffer.len() - self.parsed_position;

        if available >= needed {
            // Read chunk data (excluding trailing CRLF)
            let chunk_data = &self.buffer[self.parsed_position..self.parsed_position + chunk_size];
            self.body.extend_from_slice(chunk_data);
            self.parsed_position += needed; // Skip data and trailing CRLF
            return Ok(true);
        }

        Ok(false) // Need more data
    }

    /// Skip trailing headers after final chunk
    fn skip_trailing_headers(&mut self) -> Result<(), String> {
        // Look for final CRLF that ends the request
        if let Some(crlf_pos) = self.find_sequence(&self.buffer[self.parsed_position..], b"\r\n") {
            self.parsed_position += crlf_pos + 2;
        }
        Ok(())
    }

    /// Build final HttpRequest when parsing is complete
    fn build_request(&self) -> Result<HttpRequest, String> {
        let (method_str, uri, version) = self
            .request_line
            .as_ref()
            .ok_or("Request line not parsed")?;

        let method = crate::http::Method::from_str(method_str).ok_or("Invalid HTTP method")?;

        let headers = self.headers.as_ref().ok_or("Headers not parsed")?;

        Ok(HttpRequest {
            method,
            uri: uri.clone(),
            version: version.clone(),
            headers: headers.clone(),
            body: self.body.clone(),
        })
    }

    /// Find a byte sequence in a slice
    fn find_sequence(&self, haystack: &[u8], needle: &[u8]) -> Option<usize> {
        if needle.is_empty() || haystack.len() < needle.len() {
            return None;
        }

        println!("DEBUG: find_sequence - haystack len: {}, needle len: {}", haystack.len(), needle.len());
        println!("DEBUG: find_sequence - needle: {:?}", needle);
        println!("DEBUG: find_sequence - last 10 bytes of haystack: {:?}",
                &haystack[haystack.len().saturating_sub(10)..]);

        for i in 0..=(haystack.len() - needle.len()) {
            if haystack[i..i + needle.len()] == *needle {
                println!("DEBUG: find_sequence - found at index: {}", i);
                return Some(i);
            }
        }
        println!("DEBUG: find_sequence - not found");
        None
    }

    /// Reset connection for reuse (HTTP keep-alive)
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.state = ConnectionState::ReadingHeaders;
        self.headers = None;
        self.request_line = None;
        self.body.clear();
        self.parsed_position = 0;
    }

    /// Send response data to client
    pub fn send_response(&mut self, data: &[u8]) -> io::Result<usize> {
        self.stream.write(data)
    }

    /// Check if this connection has timed out
    pub fn is_timed_out(&self, timeout_secs: u64) -> bool {
        self.created_at.elapsed().as_secs() > timeout_secs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: These tests would need mock TcpStream to run properly
    // For now, they test the parsing logic without the I/O

    fn create_test_connection() -> StreamingConnection {
        // This is a placeholder - in real tests we'd need a mock TcpStream
        use mio::net::TcpStream;
        use std::net::{TcpListener, TcpStream as StdTcpStream};

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let std_stream = StdTcpStream::connect(addr).unwrap();
        let mio_stream = TcpStream::from_std(std_stream);

        StreamingConnection::new(mio_stream, addr).unwrap()
    }

    #[test]
    fn test_simple_request_parsing() {
        let mut conn = create_test_connection();
        let request_data = b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";

        let result = conn.add_data(request_data).unwrap();
        assert!(result.is_some());

        let request = result.unwrap();
        assert_eq!(request.method, crate::http::Method::GET);
        assert_eq!(request.uri, "/");
    }

    #[test]
    fn test_chunked_request_parsing() {
        let mut conn = create_test_connection();

        // Send request in parts to simulate network packets
        let part1 =
            b"POST /upload HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n";
        let part2 = b"5\r\nHello\r\n";
        let part3 = b"6\r\nWorld!\r\n0\r\n\r\n";

        // Headers complete but body incomplete
        assert!(conn.add_data(part1).unwrap().is_none());
        // First chunk
        assert!(conn.add_data(part2).unwrap().is_none());
        // Final chunk - request should be complete
        let result = conn.add_data(part3).unwrap();

        assert!(result.is_some());
        let request = result.unwrap();
        assert_eq!(String::from_utf8_lossy(&request.body), "HelloWorld!");
    }

    #[test]
    fn test_content_length_partial_reads() {
        let mut conn = create_test_connection();

        // Send headers first
        let headers = b"POST /upload HTTP/1.1\r\nHost: localhost\r\nContent-Length: 11\r\n\r\n";
        assert!(conn.add_data(headers).unwrap().is_none());

        // Send body in parts
        assert!(conn.add_data(b"Hello").unwrap().is_none());
        let result = conn.add_data(b"World!").unwrap();

        assert!(result.is_some());
        let request = result.unwrap();
        assert_eq!(String::from_utf8_lossy(&request.body), "HelloWorld!");
    }
}
