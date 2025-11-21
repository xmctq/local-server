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
    /// Last activity time - updated on every read/write operation
    pub last_activity: Instant,
    /// Number of requests handled on this connection
    pub requests_handled: u32,
    /// Write buffer for outgoing response data (non-blocking writes)
    pub write_buffer: Vec<u8>,
    /// Number of bytes already written from write_buffer
    pub write_position: usize,
    /// Flag to close connection after current response is sent
    pub close_after_write: bool,
}

impl StreamingConnection {
    pub fn new(stream: TcpStream, addr: SocketAddr) -> io::Result<Self> {
        let now = Instant::now();
        Ok(Self {
            stream,
            addr,
            buffer: Vec::new(),
            state: ConnectionState::ReadingHeaders,
            headers: None,
            request_line: None,
            body: Vec::new(),
            parsed_position: 0,
            created_at: now,
            last_activity: now,
            requests_handled: 0,
            write_buffer: Vec::new(),
            write_position: 0,
            close_after_write: false,
        })
    }

    /// Try to read data from socket and parse HTTP request with body size limit
    /// CRITICAL: This performs ONLY ONE read operation per call (as required by audit requirements)
    /// Returns: Ok(Some(request)) if complete request parsed, Ok(None) if need more data, Err on error
    pub fn try_read_with_limit(
        &mut self,
        max_body_size: Option<usize>,
    ) -> io::Result<Option<HttpRequest>> {
        // === SINGLE READ OPERATION PER CALL ===
        // This is called only when epoll/kqueue/IOCP reports the socket is readable
        let mut temp_buffer = [0u8; 8192];

        match self.stream.read(&mut temp_buffer) {
            Ok(0) => {
                // Client closed connection - this is normal after sending response
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "Connection closed by client",
                ));
            }
            Ok(n) => {
                // Successfully read n bytes
                let new_data = &temp_buffer[..n];
                self.buffer.extend_from_slice(new_data);
                
                // Update last activity time on successful read
                self.last_activity = Instant::now();

                // Try to parse the accumulated data
                match self.try_parse_request_with_limit(max_body_size) {
                    Ok(Some(request)) => {
                        self.requests_handled += 1;
                        return Ok(Some(request));
                    }
                    Ok(None) => {
                        // Need more data - will wait for next readable event from event loop
                        return Ok(None);
                    }
                    Err(parse_error) => {
                        // Parsing error, close connection
                        return Err(io::Error::new(io::ErrorKind::InvalidData, parse_error));
                    }
                }
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                // No data available right now - should not happen since we're called when readable
                return Ok(None);
            }
            Err(e) => {
                // I/O error - connection should be closed
                return Err(e);
            }
        }
    }

    /// Try to parse request from current buffer with body size limit
    fn try_parse_request_with_limit(
        &mut self,
        max_body_size: Option<usize>,
    ) -> Result<Option<HttpRequest>, String> {
        // Try to advance parsing based on current state
        loop {
            let old_state = self.state.clone();

            match self.state.clone() {
                ConnectionState::ReadingHeaders => {
                    if let Some(request) = self.try_parse_headers_with_limit(max_body_size)? {
                        return Ok(Some(request));
                    }
                }
                ConnectionState::ReadingBody { expected_length } => {
                    if self.try_parse_body(expected_length)? {
                        return Ok(Some(self.build_request()?));
                    }
                }
                ConnectionState::ReadingChunkedBody {
                    mut current_chunk_size,
                } => {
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

    /// Try to parse headers from buffer with body size limit
    fn try_parse_headers_with_limit(
        &mut self,
        max_body_size: Option<usize>,
    ) -> Result<Option<HttpRequest>, String> {
        let header_separator = b"\r\n\r\n";

        // Look for end of headers
        let search_slice = &self.buffer[self.parsed_position..];

        if let Some(headers_end) = self.find_sequence(search_slice, header_separator) {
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
                // Skip empty lines (allowed in HTTP)
                if line.trim().is_empty() {
                    continue;
                }

                // Check for proper header format (must contain ':')
                if let Some(colon_pos) = line.find(':') {
                    let key = line[..colon_pos].trim().to_string();
                    let value = line[colon_pos + 1..].trim().to_string();

                    // Validate header name (must not be empty and contain valid characters)
                    if key.is_empty()
                        || !key
                            .chars()
                            .all(|c| c.is_ascii() && !c.is_control() && c != ':')
                    {
                        return Err("Malformed header name".to_string());
                    }

                    headers.insert(key, value);
                } else {
                    // Line without ':' is malformed header
                    return Err("Malformed header line".to_string());
                }
            }

            self.headers = Some(headers.clone());
            self.parsed_position = absolute_headers_end + header_separator.len();

            // Determine next state based on headers - if chunked or content-length
            if let Some(transfer_encoding) = headers.get("transfer-encoding") {
                if transfer_encoding.to_lowercase().contains("chunked") {
                    self.state = ConnectionState::ReadingChunkedBody {
                        current_chunk_size: None,
                    };
                    return Ok(None); // Continue reading chunks
                }
            }

            // ... fallback to Content-Length ...

            if let Some(content_length_str) = headers.get("content-length") {
                let content_length: usize = content_length_str
                    .parse()
                    .map_err(|_| "Invalid Content-Length")?;

                // Apply body size limits from config or default
                let max_size = max_body_size.unwrap_or(10 * 1024 * 1024); // Default 10MB
                if content_length > max_size {
                    self.state = ConnectionState::Error("Request body too large".to_string());
                    return Err("Request body too large".to_string());
                }

                if content_length == 0 {
                    // No body, request is complete
                    self.state = ConnectionState::RequestComplete;
                    return Ok(Some(self.build_request()?));
                } else {
                    self.state = ConnectionState::ReadingBody {
                        expected_length: content_length,
                    };
                    return Ok(None); // Continue reading body
                }
            }

            // No Content-Length or Transfer-Encoding, assume no body
            self.state = ConnectionState::RequestComplete;
            return Ok(Some(self.build_request()?));
        }

        Ok(None) // Need more data for headers
    }

    /// Try to parse body with known Content-Length
    fn try_parse_body(&mut self, expected_length: usize) -> Result<bool, String> {
        let available_body = self.buffer.len() - self.parsed_position;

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
            // Part 1: Do we know the next chunk's size? if not, read it.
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

            // Part 2: Now we know the size of the chunk, read that many bytes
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

        for i in 0..=(haystack.len() - needle.len()) {
            if haystack[i..i + needle.len()] == *needle {
                return Some(i);
            }
        }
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
        self.write_buffer.clear();
        self.write_position = 0;
        self.close_after_write = false;
    }

    /// Queue response data for sending (non-blocking write buffer)
    /// This adds data to write buffer without actually writing
    pub fn queue_response(&mut self, data: &[u8]) {
        self.write_buffer.extend_from_slice(data);
    }

    /// Try to write buffered data to socket (non-blocking)
    /// CRITICAL: This performs ONLY ONE write operation per call (as required by I/O multiplexing)
    /// Returns: Ok(true) if all data written, Ok(false) if more writes needed, Err on error
    pub fn try_write(&mut self) -> io::Result<bool> {
        if self.write_position >= self.write_buffer.len() {
            // Nothing to write or all data written
            return Ok(true);
        }

        // === SINGLE WRITE OPERATION PER CALL ===
        // This is called only when epoll/kqueue reports the socket is writable
        let remaining = &self.write_buffer[self.write_position..];
        
        match self.stream.write(remaining) {
            Ok(0) => {
                // Socket closed
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "Failed to write to socket",
                ));
            }
            Ok(n) => {
                self.write_position += n;
                
                // Update last activity time on successful write
                self.last_activity = Instant::now();
                
                // Check if all data has been written
                if self.write_position >= self.write_buffer.len() {
                    // All data written successfully
                    self.write_buffer.clear();
                    self.write_position = 0;
                    return Ok(true);
                } else {
                    // More data to write - will wait for next writable event
                    return Ok(false);
                }
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                // Socket not ready for writing - should not happen since we're called when writable
                return Ok(false);
            }
            Err(e) => {
                // I/O error - connection should be closed
                return Err(e);
            }
        }
    }

    /// Check if there's data pending to be written
    pub fn has_pending_writes(&self) -> bool {
        self.write_position < self.write_buffer.len()
    }

    /// Check if this connection has timed out based on connection state
    /// Uses nginx-style timeouts:
    /// - Keep-alive timeout: 75s (idle connection between requests)
    /// - Read timeout: 60s (reading request headers/body)
    /// - Write timeout: 60s (sending response)
    pub fn is_timed_out(&self) -> bool {
        let idle_time = self.last_activity.elapsed().as_secs();
        
        match self.state {
            ConnectionState::ReadingHeaders | ConnectionState::ReadingBody { .. } | ConnectionState::ReadingChunkedBody { .. } => {
                // Client is sending request - use read timeout
                idle_time > 60  // client_body_timeout: 60s
            }
            _ => {
                // Connection is idle or writing response
                if self.has_pending_writes() {
                    // Currently sending response - use send timeout
                    idle_time > 60  // send_timeout: 60s
                } else {
                    // Idle between requests - use keep-alive timeout
                    idle_time > 75  // keepalive_timeout: 75s
                }
            }
        }
    }
    
    /// Legacy method for backward compatibility (uses keepalive timeout)
    #[allow(dead_code)]
    pub fn is_timed_out_legacy(&self, timeout_secs: u64) -> bool {
        self.created_at.elapsed().as_secs() > timeout_secs
    }
}

// #[cfg(test)]
// mod tests {
//     use super::*;

//     // Note: These tests would need mock TcpStream to run properly
//     // For now, they test the parsing logic without the I/O

//     fn create_test_connection() -> StreamingConnection {
//         // This is a placeholder - in real tests we'd need a mock TcpStream
//         use mio::net::TcpStream;
//         use std::net::{TcpListener, TcpStream as StdTcpStream};

//         let listener = TcpListener::bind("127.0.0.1:0").unwrap();
//         let addr = listener.local_addr().unwrap();
//         let std_stream = StdTcpStream::connect(addr).unwrap();
//         let mio_stream = TcpStream::from_std(std_stream);

//         StreamingConnection::new(mio_stream, addr).unwrap()
//     }

//     #[test]
//     fn test_simple_request_parsing() {
//         let mut conn = create_test_connection();
//         let request_data = b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";

//         let result = conn.add_data(request_data).unwrap();
//         assert!(result.is_some());

//         let request = result.unwrap();
//         assert_eq!(request.method, crate::http::Method::GET);
//         assert_eq!(request.uri, "/");
//     }

//     #[test]
//     fn test_chunked_request_parsing() {
//         let mut conn = create_test_connection();

//         // Send request in parts to simulate network packets
//         let part1 =
//             b"POST /upload HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n";
//         let part2 = b"5\r\nHello\r\n";
//         let part3 = b"6\r\nWorld!\r\n0\r\n\r\n";

//         // Headers complete but body incomplete
//         assert!(conn.add_data(part1).unwrap().is_none());
//         // First chunk
//         assert!(conn.add_data(part2).unwrap().is_none());
//         // Final chunk - request should be complete
//         let result = conn.add_data(part3).unwrap();

//         assert!(result.is_some());
//         let request = result.unwrap();
//         assert_eq!(String::from_utf8_lossy(&request.body), "HelloWorld!");
//     }

//     #[test]
//     fn test_content_length_partial_reads() {
//         let mut conn = create_test_connection();

//         // Send headers first
//         let headers = b"POST /upload HTTP/1.1\r\nHost: localhost\r\nContent-Length: 11\r\n\r\n";
//         assert!(conn.add_data(headers).unwrap().is_none());

//         // Send body in parts
//         assert!(conn.add_data(b"Hello").unwrap().is_none());
//         let result = conn.add_data(b"World!").unwrap();

//         assert!(result.is_some());
//         let request = result.unwrap();
//         assert_eq!(String::from_utf8_lossy(&request.body), "HelloWorld!");
//     }
// }
