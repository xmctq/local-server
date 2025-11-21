// Implement HTTP request parsing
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
    #[allow(dead_code)]
    pub version: String,
    pub headers: Headers,
    pub body: Vec<u8>,
}

impl HttpRequest {

    #[allow(dead_code)]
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
                    
                    // Simple URL decode - just handle space encoding
                    let decoded_key = key.replace("%20", " ").replace("+", " ");
                    let decoded_value = value.replace("%20", " ").replace("+", " ");
                    params.insert(decoded_key, decoded_value);
                } else {
                    // handle key without value (exmp ?debug)
                    let decoded_key = pair.replace("%20", " ").replace("+", " ");
                    params.insert(decoded_key, String::new());
                }
            }
        }
        
        params
    }

    #[allow(dead_code)]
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
    
}
