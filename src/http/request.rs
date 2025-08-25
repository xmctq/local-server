// TODO: Implement HTTP request parsing
// - Parse request line (method, URI, HTTP version)  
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
    pub fn parse(_data: &[u8]) -> Result<Self, String> {
        // TODO: Implement request parsing logic
        todo!("Implement HTTP request parsing")
    }
}