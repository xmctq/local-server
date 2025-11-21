use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone)]
pub enum HttpError {
    BadRequest,
    Unauthorized,
    Forbidden,
    NotFound,
    MethodNotAllowed,
    UriTooLong,
    PayloadTooLarge,
    InternalServerError,
}

impl HttpError {
    pub fn status_code(&self) -> u16 {
        match self {
            HttpError::BadRequest => 400,
            HttpError::Unauthorized => 401,
            HttpError::Forbidden => 403,
            HttpError::NotFound => 404,
            HttpError::MethodNotAllowed => 405,
            HttpError::UriTooLong => 414,
            HttpError::PayloadTooLarge => 413,
            HttpError::InternalServerError => 500,
        }
    }

    pub fn reason_phrase(&self) -> &'static str {
        match self {
            HttpError::BadRequest => "Bad Request",
            HttpError::Unauthorized => "Unauthorized",
            HttpError::Forbidden => "Forbidden",
            HttpError::NotFound => "Not Found",
            HttpError::MethodNotAllowed => "Method Not Allowed",
            HttpError::UriTooLong => "URI Too Long",
            HttpError::PayloadTooLarge => "Payload Too Large",
            HttpError::InternalServerError => "Internal Server Error",
        }
    }

    pub fn default_page(&self) -> String {
        match self {
            HttpError::Unauthorized => {
                format!(
                    "<!DOCTYPE html>\n<html>\n<head>\n<title>{} {}</title>\n</head>\n<body>\n<h1>{} {}</h1>\n<p>You need to be logged in to access this resource.</p>\n<p><a href=\"/login\">Login</a></p>\n</body>\n</html>",
                    self.status_code(),
                    self.reason_phrase(),
                    self.status_code(),
                    self.reason_phrase()
                )
            }
            _ => {
                format!(
                    "<!DOCTYPE html>\n<html>\n<head>\n<title>{} {}</title>\n</head>\n<body>\n<h1>{} {}</h1>\n</body>\n</html>",
                    self.status_code(),
                    self.reason_phrase(),
                    self.status_code(),
                    self.reason_phrase()
                )
            }
        }
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.status_code(), self.reason_phrase())
    }
}

pub struct ErrorPages {
    pages: HashMap<u16, String>,
}

impl ErrorPages {
    pub fn new() -> Self {
        ErrorPages {
            pages: HashMap::new(),
        }
    }

    pub fn load_custom_pages(&mut self, custom_pages: &HashMap<u16, String>) {
        for (code, path) in custom_pages {
            if let Ok(content) = std::fs::read_to_string(path) {
                self.pages.insert(*code, content);
            }
        }
    }

    pub fn get_page(&self, error: &HttpError) -> String {
        let code = error.status_code();

        // Try custom page first
        if let Some(custom_page) = self.pages.get(&code) {
            return custom_page.clone();
        }

        // Try default static page
        let default_static_path = format!("static/errors/{}.html", code);
        if let Ok(content) = std::fs::read_to_string(&default_static_path) {
            return content;
        }

        // Fallback to hardcoded default
        error.default_page()
    }
}