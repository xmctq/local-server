// TODO: Implement HTTP response building
// - Status codes and reason phrases
// - Header management  
// - Body handling (static files, CGI output, error pages)
// - Cookie setting

use super::Headers;

/// Represents an HTTP response
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub version: String,
    pub status_code: u16,
    pub reason_phrase: String,
    pub headers: Headers,
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// Create a new response. If `reason_phrase` is `None`, we use the standard phrase.
    pub fn new(status_code: u16, reason_phrase: Option<String>, body: Vec<u8>) -> Self {
        let mut headers = Headers::new();
        headers.insert("content-length".into(), body.len().to_string());
        headers.insert("connection".into(), "close".into());

        HttpResponse {
            version: "HTTP/1.1".to_string(),
            status_code,
            reason_phrase: reason_phrase.unwrap_or_else(|| reason_phrase_for(status_code).to_string()),
            headers,
            body,
        }
    }

    /// Convenience: 200 OK with body
    pub fn ok(body: Vec<u8>) -> Self {
        HttpResponse::new(200, None, body)
    }

    /// Convenience: error response with text body
    pub fn error(status_code: u16, message: &str) -> Self {
        HttpResponse::new(status_code, None, message.as_bytes().to_vec())
    }

    /// Serialize to bytes for sending over TCP
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut response = Vec::new();
        let status_line = format!("{} {} {}\r\n", self.version, self.status_code, self.reason_phrase);
        response.extend_from_slice(status_line.as_bytes());

        for (k, v) in self.headers.iter() {
            let line = format!("{}: {}\r\n", k, v);
            response.extend_from_slice(line.as_bytes());
        }

        response.extend_from_slice(b"\r\n"); // End of headers
        response.extend_from_slice(&self.body);
        response
    }
}

/// Map standard HTTP status codes to reason phrases
fn reason_phrase_for(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        _ => "Unknown",
    }
}
