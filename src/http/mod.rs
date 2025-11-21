pub mod request;
pub mod response;
pub mod multipart;

use std::collections::HashMap;

pub use request::HttpRequest;
pub use response::HttpResponse;

#[derive(Debug, PartialEq, Clone)]
pub enum Method {
    GET,
    POST,
    DELETE,
    HEAD,
    PUT,
    OPTIONS,
    Unknown(String), // For methods we don't support but are syntactically valid
}

impl Method {
    pub fn from_str(s: &str) -> Option<Method> {
        match s.to_uppercase().as_str() {
            "GET" => Some(Method::GET),
            "POST" => Some(Method::POST),
            "DELETE" => Some(Method::DELETE),
            "HEAD" => Some(Method::HEAD),
            "PUT" => Some(Method::PUT),
            "OPTIONS" => Some(Method::OPTIONS),
            _ => {
                // Check if it's a valid HTTP method name (letters only, reasonable length)
                if s.chars().all(|c| c.is_ascii_alphabetic()) && s.len() <= 20 && !s.is_empty() {
                    Some(Method::Unknown(s.to_uppercase()))
                } else {
                    None // Invalid method syntax
                }
            }
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Method::GET => "GET",
            Method::POST => "POST",
            Method::DELETE => "DELETE",
            Method::HEAD => "HEAD",
            Method::PUT => "PUT",
            Method::OPTIONS => "OPTIONS",
            Method::Unknown(method) => method,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Headers {
    headers: HashMap<String, String>,
}

impl Headers {
    pub fn new() -> Self {
        Headers {
            headers: HashMap::new(),
        }
    }

    pub fn insert(&mut self, key: String, value: String) {
        self.headers.insert(key.to_lowercase(), value);
    }

    pub fn get(&self, key: &str) -> Option<&String> {
        self.headers.get(&key.to_lowercase())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &String)> {
        self.headers.iter()
    }
}