// TODO: Implement HTTP response building
// - Status codes and reason phrases
// - Header management
// - Body handling (static files, CGI output, error pages)
// - Cookie setting

use super::Headers;
use crate::error::{HttpError, ErrorPages};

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
    /// Create a new response from HttpError
    pub fn from_error(error: HttpError) -> Self {
        let mut headers = Headers::new();
        headers.insert("Content-Type".into(), "text/html; charset=utf-8".into());
        headers.insert("Content-Length".into(), error.default_page().len().to_string());
        headers.insert("Connection".into(), "close".into());

        HttpResponse {
            version: "HTTP/1.1".to_string(),
            status_code: error.status_code(),
            reason_phrase: error.reason_phrase().to_string(),
            headers,
            body: error.default_page().into_bytes(),
        }
    }

    /// Convenience: 200 OK with body
    pub fn ok(body: &[u8], mime_type: &str) -> Self {
        let mut headers = Headers::new();
        // Add charset=utf-8 for text content types
        let content_type = if mime_type.starts_with("text/") && !mime_type.contains("charset") {
            format!("{}; charset=utf-8", mime_type)
        } else {
            mime_type.to_string()
        };
        headers.insert("Content-Type".into(), content_type);
        headers.insert("Content-Length".into(), body.len().to_string());
        headers.insert("Connection".into(), "keep-alive".into());

        HttpResponse {
            version: "HTTP/1.1".into(),
            status_code: 200,
            reason_phrase: "OK".into(),
            headers,
            body: body.to_vec(),
        }
    }

    /// Convenience: error response with HTML body
    pub fn error(code: u16, _message: &str) -> Self {
        // Map common status codes to HttpError
        let http_error = match code {
            400 => HttpError::BadRequest,
            401 => HttpError::Unauthorized,
            403 => HttpError::Forbidden,
            404 => HttpError::NotFound,
            405 => HttpError::MethodNotAllowed,
            413 => HttpError::PayloadTooLarge,
            414 => HttpError::UriTooLong,
            500 => HttpError::InternalServerError,
            _ => HttpError::InternalServerError, // Default for unknown codes
        };

        Self::from_error(http_error)
    }

    /// Error response with custom error pages
    pub fn error_with_pages(code: u16, _message: &str, error_pages: &ErrorPages) -> Self {
        let http_error = match code {
            400 => HttpError::BadRequest,
            401 => HttpError::Unauthorized,
            403 => HttpError::Forbidden,
            404 => HttpError::NotFound,
            405 => HttpError::MethodNotAllowed,
            413 => HttpError::PayloadTooLarge,
            414 => HttpError::UriTooLong,
            500 => HttpError::InternalServerError,
            _ => HttpError::InternalServerError,
        };

        Self::from_error_with_pages(http_error, error_pages)
    }

    /// Create response from HttpError with custom error pages
    pub fn from_error_with_pages(error: HttpError, error_pages: &ErrorPages) -> Self {
        let body_content = error_pages.get_page(&error);

        let mut headers = Headers::new();
        headers.insert("Content-Type".into(), "text/html; charset=utf-8".into());
        headers.insert("Content-Length".into(), body_content.len().to_string());
        headers.insert("Connection".into(), "close".into());

        HttpResponse {
            version: "HTTP/1.1".to_string(),
            status_code: error.status_code(),
            reason_phrase: error.reason_phrase().to_string(),
            headers,
            body: body_content.into_bytes(),
        }
    }

    pub fn redirect(location: &str) -> Self {
        let mut headers = Headers::new();
        headers.insert("Location".into(), location.into());
        headers.insert("Connection".into(), "close".into());

        HttpResponse {
            version: "HTTP/1.1".into(),
            status_code: 302,
            reason_phrase: "Found".into(),
            headers,
            body: Vec::new(),
        }
    }

    /// HEAD response - same as GET but with no body
    pub fn head(mime_type: &str, content_length: usize) -> Self {
        let mut headers = Headers::new();
        // Add charset=utf-8 for text content types
        let content_type = if mime_type.starts_with("text/") && !mime_type.contains("charset") {
            format!("{}; charset=utf-8", mime_type)
        } else {
            mime_type.to_string()
        };
        headers.insert("Content-Type".into(), content_type);
        headers.insert("Content-Length".into(), content_length.to_string());
        headers.insert("Connection".into(), "keep-alive".into());

        HttpResponse {
            version: "HTTP/1.1".into(),
            status_code: 200,
            reason_phrase: "OK".into(),
            headers,
            body: Vec::new(), // HEAD responses have no body
        }
    }

    /// OPTIONS response for CORS and method discovery
    pub fn options_response() -> Self {
        let mut headers = Headers::new();
        headers.insert("Allow".into(), "GET, POST, PUT, DELETE, HEAD, OPTIONS".into());
        headers.insert("Access-Control-Allow-Methods".into(), "GET, POST, PUT, DELETE, HEAD, OPTIONS".into());
        headers.insert("Access-Control-Allow-Origin".into(), "*".into());
        headers.insert("Content-Length".into(), "0".into());
        headers.insert("Connection".into(), "close".into());

        HttpResponse {
            version: "HTTP/1.1".into(),
            status_code: 200,
            reason_phrase: "OK".into(),
            headers,
            body: Vec::new(),
        }
    }

    /// Serialize to bytes for sending over TCP
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut response = format!(
            "{} {} {}\r\n",
            self.version, self.status_code, self.reason_phrase
        );

        for (key, value) in self.headers.iter() {
            response.push_str(&format!("{}: {}\r\n", key, value));
        }

        response.push_str("\r\n"); // header/body separator

        let mut bytes = response.into_bytes();
        bytes.extend_from_slice(&self.body);
        bytes
    }
}