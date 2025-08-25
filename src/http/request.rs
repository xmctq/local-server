// TODO: Implement HTTP request parsing
// - Parse request line (method, URI, HTTP version)  (done)
// - Parse headers
// - Handle query parameters
// - Parse cookies
// - Handle chunked vs content-length body parsing

use super::{Headers, Method};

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
        let body = data[headers_end + separator.len()..].to_vec();
        
        // vlidate headers are valid UTF-8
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
        
    }
}