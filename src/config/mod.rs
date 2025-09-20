use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    pub servers: Vec<ServerConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServerConfig {
    pub host: String,
    pub ports: Vec<u16>,
    pub server_name: Option<String>,
    pub error_pages: Option<HashMap<u16, String>>,
    pub client_max_body_size: Option<usize>,
    pub routes: Vec<RouteConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RouteConfig {
    pub path: String,
    pub methods: Option<Vec<String>>,
    pub redirect: Option<String>,
    pub root: Option<String>,
    pub index: Option<String>,
    pub directory_listing: Option<bool>,
    pub cgi_extension: Option<String>,
    pub cgi_path: Option<String>,
}

impl Config {
    pub fn from_file(path: &str) -> Result<Self, io::Error> {
        let content = fs::read_to_string(path)?;
        let config: Config = serde_json::from_str(&content)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        // Validate configuration
        config.validate();

        Ok(config)
    }

    pub fn validate(&self) {
        for server in &self.servers {
            for route in &server.routes {
                if let Some(root) = &route.root {
                    if !Path::new(root).exists() {
                        eprintln!("Warning: Route '{}' configured with root directory '{}' that doesn't exist",
                                 route.path, root);
                    }
                }

                // Check error pages if configured
                if let Some(error_pages) = &server.error_pages {
                    for (code, page_path) in error_pages {
                        if !Path::new(page_path).exists() {
                            eprintln!("Warning: Error page for status {} configured with path '{}' that doesn't exist",
                                     code, page_path);
                        }
                    }
                }
            }
        }
    }

    #[allow(dead_code)]
    pub fn default() -> Self {
        Config {
            servers: vec![ServerConfig {
                host: "127.0.0.1".to_string(),
                ports: vec![8080],
                server_name: None,
                error_pages: None,
                client_max_body_size: Some(1024 * 1024), // 1MB default
                routes: vec![RouteConfig {
                    path: "/".to_string(),
                    methods: Some(vec!["GET".to_string(), "POST".to_string(), "DELETE".to_string()]),
                    redirect: None,
                    root: Some("www".to_string()),
                    index: Some("index.html".to_string()),
                    directory_listing: Some(false),
                    cgi_extension: None,
                    cgi_path: None,
                }],
            }],
        }
    }
}