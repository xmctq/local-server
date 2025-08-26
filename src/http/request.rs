// TODO: Implement HTTP request parsing
// - Parse request line (method, URI, HTTP version)  (done)
// - Parse headers (done)
// - Handle query parameters (done)
// - Parse cookies (done)
// - Handle chunked vs content-length body parsing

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
        
        // body validation
        Self::validate_body_consistency(&headers, &body)?;
        
        Ok(HttpRequest {
            method,
            uri,
            version,
            headers,
            body,
        })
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
            
            // Parse key=value pairs separated by &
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
                    // Handle key without value (exmp ?debug)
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
        
        // Get the Cookie header
        if let Some(cookie_header) = self.headers.get("cookie") {
            // Split by semicolon to get individual cookies
            for cookie_pair in cookie_header.split(';') {
                let cookie_pair = cookie_pair.trim();
                
                if cookie_pair.is_empty() {
                    continue;
                }
                
                // Find the first = to split name and value
                if let Some(eq_pos) = cookie_pair.find('=') {
                    let name = cookie_pair[..eq_pos].trim();
                    let value = cookie_pair[eq_pos + 1..].trim();
                    
                    if !name.is_empty() {
                        // Basic cookie value decoding (remove quotes if present)
                        let decoded_value = if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
                            &value[1..value.len()-1]
                        } else {
                            value
                        };
                        
                        cookies.insert(name.to_string(), decoded_value.to_string());
                    }
                } else {
                    // Handle cookies without values (rare but possible)
                    let name = cookie_pair.trim();
                    if !name.is_empty() {
                        cookies.insert(name.to_string(), String::new());
                    }
                }
            }
        }
        
        cookies
    }
    
    // Simple URL decoding helper
    fn url_decode(input: &str) -> Result<String, String> {
        let mut result = String::new();
        let mut chars = input.chars().peekable();
        
        while let Some(ch) = chars.next() {
            match ch {
                '%' => {
                    // get next two characters for hex code
                    let hex: String = chars.by_ref().take(2).collect();
                    if hex.len() == 2 {
                        if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                            result.push(byte as char);
                        } else {
                            return Err("Invalid URL encoding".to_string());
                        }
                    } else {
                        return Err("Invalid URL encoding".to_string());
                    }
                }
                '+' => result.push(' '), 
                _ => result.push(ch),
            }
        }
        
        Ok(result)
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
    
    fn validate_body_consistency(headers: &Headers, body: &[u8]) -> Result<(), String> {
        // check Content-Length consistency
        if let Some(content_length_str) = headers.get("content-length") {
            let content_length: usize = content_length_str.parse()
                .map_err(|_| "Invalid Content-Length header: not a number")?;
            
            if body.len() != content_length {
                return Err(format!(
                    "Body size mismatch: Content-Length says {} but got {} bytes", 
                    content_length, body.len()
                ));
            }
        }
        
        // basic body size limit 
        if body.len() > 10_000_000 { // 10MB limit
            return Err("Request body too large".to_string());
        }
        
        Ok(())
        
    }
}