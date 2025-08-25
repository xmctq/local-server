// TODO: Implement HTTP response building
// - Status codes and reason phrases
// - Header management  
// - Body handling (static files, CGI output, error pages)
// - Cookie setting

use super::Headers;

#[derive(Debug)]
pub struct HttpResponse {
    pub status_code: u16,
    pub reason_phrase: String,
    pub headers: Headers,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn new(status_code: u16, reason_phrase: String) -> Self {
        // TODO: Implement response creation
        todo!("Implement HTTP response creation")
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        // TODO: Format response as HTTP/1.1 format
        todo!("Format response to bytes")
    }
}