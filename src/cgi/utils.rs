use std::borrow::Cow;
use crate::http::HttpResponse;

/// Simple URL decoding without external dependencies
/// Result type is Cow<str> : stands for "Clone on Write" - allows efficient handling of borrowed and owned data (Borrow the original string when possible. Clone it only if necessary)         
pub fn url_decode(input: &str) -> Result<Cow<str>, std::fmt::Error> {

    let mut result = String::new();
    let mut chars = input.chars();
    
    while let Some(ch) = chars.next() {
        match ch {
            '%' => {
                // Get next two characters as hex digits
                let hex: String = chars.by_ref().take(2).collect();
                if hex.len() == 2 {
                    // Convert hex to byte and then to char
                    if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                        result.push(byte as char);
                    } else {
                        // Invalid hex, keep as is
                        result.push(ch);
                        result.push_str(&hex);
                    }
                } else {
                    result.push(ch);
                    result.push_str(&hex);
                }
            }
            // Convert '+' to space
            '+' => result.push(' '),
            // Regular character, keep as is
            _ => result.push(ch),
        }
    }
    
    Ok(Cow::Owned(result))
}

/// Check if a string is a valid CGI script path
pub fn is_valid_script_path(path: &str) -> bool {
    // Basic validation - no directory traversal, reasonable length
    !path.contains("..") && path.len() < 1000 && !path.is_empty()
}

/// Extract file extension from a path
pub fn get_file_extension(path: &str) -> Option<&str> {
    std::path::Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
}

/// Parse CGI script output into HttpResponse
pub fn parse_cgi_output(output: Vec<u8>) -> HttpResponse {
    // Find the separator between headers and body
    let separator = b"\r\n\r\n";

    // Find the header/body separator using a sliding window search
    if let Some(pos) = output.windows(4).position(|w| w == separator) {
        let headers_bytes = &output[..pos]; // Headers are everything before the separator position
        let body = &output[pos + 4..]; // Body is everything after the separator
        
        // Parse headers
        let headers_str = String::from_utf8_lossy(headers_bytes);
        let mut response = HttpResponse::ok(body, "text/html"); // Default
        
        // Process each header line - .lines() splits on \r\n or \n
        for line in headers_str.lines() {
            if let Some(colon_pos) = line.find(':') { // colon separates header name and value
                let header_name = line[..colon_pos].trim().to_lowercase();
                let header_value = line[colon_pos + 1..].trim();
                
                // Handle known headers
                match header_name.as_str() {
                    "content-type" => {
                        response = HttpResponse::ok(body, header_value);
                    }
                    "status" => {
                        if let Ok(status) = header_value.split_whitespace().next().unwrap_or("200").parse::<u16>() { // Extract status code and convert to number
                            response.status_code = status;
                            response.reason_phrase = header_value.split_whitespace().skip(1).collect::<Vec<_>>().join(" "); // Words after status code
                            // If no reason phrase provided, use default
                            if response.reason_phrase.is_empty() {
                                response.reason_phrase = "OK".to_string();
                            }
                        }
                    }
                    _ => {
                        // Handle other headers generically - for example, Set-Cookie, Cache-Control, etc.
                        response.headers.insert(header_name, header_value.to_string());
                    }
                }
            }
        }
        
        response
    } else {
        // No headers separator found, treat entire output as body
        HttpResponse::ok(&output, "text/html")
    }
}