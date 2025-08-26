// TODO: Implement HTTP request parsing
// - Parse request line (method, URI, HTTP version)  (done)
// - Parse headers (done)
// - Handle query parameters (done)
// - Parse cookies (done)
// - Handle chunked vs content-length body parsing (done)

use super::{Headers, Method};
use std::collections::HashMap;

#[derive(Debug)]
pub struct HttpRequest {
    pub method: Method,
    pub uri: String,
    pub version: String,
    pub headers: Headers,
    pub body: Vec<u8>,
}

impl HttpRequest {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        // find the separator between headers and body
        let separator = b"\r\n\r\n";
        let headers_end = data
            .windows(separator.len())
            .position(|window| window == separator)
            .ok_or("Invalid HTTP request: missing header/body separator")?;
        
        let headers_data = &data[..headers_end];
        let body_start = headers_end + separator.len(); // Store the start position
        
        // validate headers are valid UTF-8
        let headers_str = std::str::from_utf8(headers_data)
            .map_err(|_| "Invalid HTTP request: headers contain invalid UTF-8")?;
        
        // split into lines
        let lines: Vec<&str> = headers_str.split("\r\n").collect();
        if lines.is_empty() {
            return Err("Invalid HTTP request: no request line found".to_string());
        }
        
        let request_line = lines[0];
        let header_lines = &lines[1..];
        
        // parse request line
        let request_parts: Vec<&str> = request_line.split_whitespace().collect();
        if request_parts.len() != 3 {
            return Err("Invalid HTTP request: malformed request line".to_string());
        }
        
        let method = Method::from_str(request_parts[0])
            .ok_or_else(|| format!("Unsupported HTTP method: {}", request_parts[0]))?;
        
        let uri = request_parts[1].to_string();
        let version = request_parts[2].to_string();
        
        // validate HTTP version format
        if !version.starts_with("HTTP/") {
            return Err(format!("Invalid HTTP version format: {}", version));
        }
        
        // URI validation
        Self::validate_uri(&uri)?;

        // parse headers
        let mut headers = Headers::new();
        for line in header_lines {
            if line.is_empty() {
                continue; 
            }
            
            let colon_pos = line.find(':')
                .ok_or_else(|| format!("Invalid header line: missing colon: {}", line))?;
            
            let header_name = line[..colon_pos].trim();
            let header_value = line[colon_pos + 1..].trim();
            
            if header_name.is_empty() {
                return Err(format!("Invalid header: empty header name: {}", line));
            }
            
            // Validate header name format
            Self::validate_header_name(header_name)?;
            
            headers.insert(header_name.to_string(), header_value.to_string());
        }

        // HTTP/1.1 specific validations
        Self::validate_http11_requirements(&headers, &version)?;
        
        // parse the body using the headers (MOVED HERE)
        let body = Self::parse_body(&data[body_start..], &headers)?;
        
        Ok(HttpRequest {
            method,
            uri,
            version,
            headers,
            body,
        })
    }

    fn parse_body(body_data: &[u8], headers: &Headers) -> Result<Vec<u8>, String> {
        // Check for chunked transfer encoding
        if let Some(transfer_encoding) = headers.get("transfer-encoding") {
            if transfer_encoding.to_lowercase().contains("chunked") {
                return Self::parse_chunked_body(body_data);
            }
        }
        
        // Handle Content-Length body
        if let Some(content_length_str) = headers.get("content-length") {
            let content_length: usize = content_length_str.parse()
                .map_err(|_| "Invalid Content-Length header: not a number")?;
            
            if body_data.len() < content_length {
                return Err("Incomplete request body".to_string());
            }
            
            return Ok(body_data[..content_length].to_vec());
        }
        
        // No Content-Length or Transfer-Encoding, assume no body
        Ok(Vec::new())
    }

    fn parse_chunked_body(body_data: &[u8]) -> Result<Vec<u8>, String> {
        let mut result = Vec::new();
        let mut pos = 0;
        
        loop {
            // Check if we have enough data to read a chunk size line
            if pos >= body_data.len() {
                return Err("Invalid chunked encoding: unexpected end of data".to_string());
            }
            
            // find the end of the chunk size line (\r\n)
            let size_line_end = Self::find_crlf(&body_data[pos..])
                .ok_or("Invalid chunked encoding: missing chunk size line ending")?;
            
            // validate bounds before slice
            if pos + size_line_end > body_data.len() {
                return Err("Invalid chunked encoding: chunk size line out of bounds".to_string());
            }
            
            // extract chunk size line
            let size_line = std::str::from_utf8(&body_data[pos..pos + size_line_end])
                .map_err(|_| "Invalid chunked encoding: chunk size not UTF-8")?;
            
            // parse chunk size (hex) - ignore chunk extensions after ';'
            let size_str = size_line.split(';').next().unwrap_or("").trim();
            
            // validate chunk size is not empty
            if size_str.is_empty() {
                return Err("Invalid chunked encoding: empty chunk size".to_string());
            }
            
            let chunk_size = usize::from_str_radix(size_str, 16)
                .map_err(|_| format!("Invalid chunked encoding: invalid chunk size '{}'", size_str))?;
            
            // move position past size line and \r\n
            pos += size_line_end + 2;
            
            // if chunk size is 0, this is the last chunk
            if chunk_size == 0 {
                // look for final \r\n
                if pos + 1 < body_data.len() && &body_data[pos..pos + 2] == b"\r\n" {
                    break;
                } else if pos < body_data.len() {
                    break;
                }
                break;
            }
            
            if pos + chunk_size + 2 > body_data.len() {
                return Err("Invalid chunked encoding: incomplete chunk data".to_string());
            }
            
            result.extend_from_slice(&body_data[pos..pos + chunk_size]);
            
            pos += chunk_size;
            
            if pos + 2 > body_data.len() || &body_data[pos..pos + 2] != b"\r\n" {
                return Err("Invalid chunked encoding: chunk not terminated with \\r\\n".to_string());
            }
            
            pos += 2;
        }
        
        Ok(result)
    }

    pub fn query_params(&self) -> HashMap<String, String> {
        let mut params = HashMap::new();

        // find the query string from after '?'
        if let Some(query_start) = self.uri.find('?') {
            let query_string = &self.uri[query_start + 1..];
            
            // Handle fragment (#) and remove everything after it
            let query_string = if let Some(fragment_pos) = query_string.find('#') {
                &query_string[..fragment_pos]
            } else {
                query_string
            };
            
            for pair in query_string.split('&') {
                if pair.is_empty() {
                    continue;
                }
                
                if let Some(eq_pos) = pair.find('=') {
                    let key = &pair[..eq_pos];
                    let value = &pair[eq_pos + 1..];
                    
                    // URL decode key and value
                    if let (Ok(decoded_key), Ok(decoded_value)) = 
                        (Self::url_decode(key), Self::url_decode(value)) {
                        params.insert(decoded_key, decoded_value);
                    }
                } else {
                    // handle key without value (exmp ?debug)
                    if let Ok(decoded_key) = Self::url_decode(pair) {
                        params.insert(decoded_key, String::new());
                    }
                }
            }
        }
        
        params
    }

    pub fn cookies(&self) -> HashMap<String, String> {
        let mut cookies = HashMap::new();
        
        // get the Cookie header
        if let Some(cookie_header) = self.headers.get("cookie") {
            // Split by semicolon to get individual cookies
            for cookie_pair in cookie_header.split(';') {
                let cookie_pair = cookie_pair.trim();
                
                if cookie_pair.is_empty() {
                    continue;
                }
                
                if let Some(eq_pos) = cookie_pair.find('=') {
                    let name = cookie_pair[..eq_pos].trim();
                    let value = cookie_pair[eq_pos + 1..].trim();
                    
                    if !name.is_empty() {
                        let decoded_value = if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
                            &value[1..value.len()-1]
                        } else {
                            value
                        };
                        
                        cookies.insert(name.to_string(), decoded_value.to_string());
                    }
                } else {
                    // handle cookies without values (rare but possible)
                    let name = cookie_pair.trim();
                    if !name.is_empty() {
                        cookies.insert(name.to_string(), String::new());
                    }
                }
            }
        }
        
        cookies
    }
    
    fn url_decode(input: &str) -> Result<String, String> {
        let mut bytes = Vec::new();
        let mut chars = input.chars().peekable();
        
        while let Some(ch) = chars.next() {
            match ch {
                '%' => {
                    let hex: String = chars.by_ref().take(2).collect();
                    if hex.len() == 2 {
                        if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                            bytes.push(byte);
                        } else {
                            return Err("Invalid URL encoding: invalid hex sequence".to_string());
                        }
                    } else {
                        return Err("Invalid URL encoding: incomplete hex sequence".to_string());
                    }
                }
                '+' => bytes.push(b' '), // + becomes space in query params
                _ => {
                    // handle regular characters (convert back to UTF-8 bytes)
                    let char_str = ch.to_string();
                    bytes.extend_from_slice(char_str.as_bytes());
                }
            }
        }
        
        // Convert bytes back to valid UTF-8 string
        String::from_utf8(bytes)
            .map_err(|_| "Invalid URL encoding: result is not valid UTF-8".to_string())
    }
        
    fn validate_uri(uri: &str) -> Result<(), String> {
        // check URI length (RFC suggests 8000 chars max)
        if uri.len() > 8000 {
            return Err("URI too long".to_string());
        }
        
        // check for directory traversal
        if uri.contains("../") || uri.contains("..\\") {
            return Err("URI contains directory traversal".to_string());
        }
        
        // check for null bytes or control characters
        if uri.chars().any(|c| c.is_control() && c != '\t') {
            return Err("URI contains invalid characters".to_string());
        }
        
        Ok(())
    }
    
    fn validate_header_name(name: &str) -> Result<(), String> {
        // header names should not contain spaces or special chars (RFC 7230)
        if name.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(format!("Invalid header name: {}", name));
        }
        
        Ok(())
    }
    
    fn validate_http11_requirements(headers: &Headers, version: &str) -> Result<(), String> {
        // HTTP/1.1 requires Host header
        if version == "HTTP/1.1" && headers.get("host").is_none() {
            return Err("HTTP/1.1 request missing required Host header".to_string());
        }
        
        Ok(())
    }
        
    fn find_crlf(data: &[u8]) -> Option<usize> {
        data.windows(2).position(|window| window == b"\r\n")
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_get_request() {
        let request_data = b"GET /index.html HTTP/1.1\r\nHost: localhost:8080\r\n\r\n";
        let result = HttpRequest::parse(request_data);
        
        assert!(result.is_ok());
        let request = result.unwrap();
        assert_eq!(request.method, Method::GET);
        assert_eq!(request.uri, "/index.html");
        assert_eq!(request.version, "HTTP/1.1");
        assert_eq!(request.headers.get("host").unwrap(), "localhost:8080");
        assert!(request.body.is_empty());
    }

    #[test]
    fn test_post_with_content_length() {
        let request_data = b"POST /api/users HTTP/1.1\r\nHost: localhost\r\nContent-Length: 13\r\n\r\nHello, World!";
        let result = HttpRequest::parse(request_data);
        
        assert!(result.is_ok());
        let request = result.unwrap();
        assert_eq!(request.method, Method::POST);
        assert_eq!(request.uri, "/api/users");
        assert_eq!(request.body, b"Hello, World!");
    }

    #[test]
    fn test_chunked_encoding() {
        let request_data = b"POST /upload HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nHello\r\n6\r\nWorld!\r\n0\r\n\r\n";
        let result = HttpRequest::parse(request_data);
        
        assert!(result.is_ok());
        let request = result.unwrap();
        assert_eq!(request.method, Method::POST);
        assert_eq!(String::from_utf8_lossy(&request.body), "HelloWorld!");
    }

    #[test]
    fn test_query_parameters() {
        let request_data = b"GET /search?q=rust+programming&limit=10&debug HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let result = HttpRequest::parse(request_data);
        
        assert!(result.is_ok());
        let request = result.unwrap();
        let params = request.query_params();
        
        assert_eq!(params.get("q").unwrap(), "rust programming");
        assert_eq!(params.get("limit").unwrap(), "10");
        assert_eq!(params.get("debug").unwrap(), "");
    }

    #[test]
    fn test_cookies() {
        let request_data = b"GET /dashboard HTTP/1.1\r\nHost: localhost\r\nCookie: session=abc123; user=john; theme=dark\r\n\r\n";
        let result = HttpRequest::parse(request_data);
        
        assert!(result.is_ok());
        let request = result.unwrap();
        let cookies = request.cookies();
        
        assert_eq!(cookies.get("session").unwrap(), "abc123");
        assert_eq!(cookies.get("user").unwrap(), "john");
        assert_eq!(cookies.get("theme").unwrap(), "dark");
    }

    #[test]
    fn test_error_cases() {
        // Test malformed request
        let bad_request = b"GET /path\r\nHost: localhost\r\n\r\n"; // Missing HTTP version
        assert!(HttpRequest::parse(bad_request).is_err());
        
        // Test directory traversal
        let traversal = b"GET /../../../etc/passwd HTTP/1.1\r\nHost: localhost\r\n\r\n";
        assert!(HttpRequest::parse(traversal).is_err());
        
        // Test missing Host header for HTTP/1.1
        let no_host = b"GET /path HTTP/1.1\r\n\r\n";
        assert!(HttpRequest::parse(no_host).is_err());
    }
}