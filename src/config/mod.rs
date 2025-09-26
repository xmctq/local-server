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
        let mut config: Config = serde_json::from_str(&content)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        // Clean and validate configuration
        config.clean_and_validate();

        Ok(config)
    }

    pub fn clean_and_validate(&mut self) {
        // First, clean duplicate ports from each server
        for (server_idx, server) in self.servers.iter_mut().enumerate() {
            Self::clean_duplicate_ports_in_server(server, server_idx);
        }

        // Then validate the cleaned configuration
        self.validate();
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

        // Check for port conflicts across different servers (legitimate virtual hosting)
        self.validate_cross_server_port_conflicts();

        // Check for duplicate server names on shared ports (invalid virtual hosting)
        self.validate_duplicate_server_names();
    }

    fn clean_duplicate_ports_in_server(server: &mut ServerConfig, server_idx: usize) {
        use std::collections::HashSet;
        let original_ports = server.ports.clone();
        let mut seen_ports = HashSet::new();
        let mut cleaned_ports = Vec::new();
        let mut duplicates = Vec::new();

        for &port in &original_ports {
            if seen_ports.insert(port) {
                cleaned_ports.push(port);
            } else {
                duplicates.push(port);
            }
        }

        if !duplicates.is_empty() {
            let default_name = format!("Server {}", server_idx + 1);
            let server_name = server.server_name.as_deref().unwrap_or(&default_name);
            eprintln!("🚨 Configuration Error: Server '{}' has duplicate port(s): {:?}",
                     server_name, duplicates);
            eprintln!("   Duplicate ports detected and automatically removed.");
            eprintln!("   Original ports: {:?} → Cleaned ports: {:?}", original_ports, cleaned_ports);

            // Update the server's ports with the cleaned list
            server.ports = cleaned_ports;
        }
    }

    fn validate_cross_server_port_conflicts(&self) {
        use std::collections::HashMap;
        let mut port_to_servers: HashMap<(String, u16), Vec<usize>> = HashMap::new();

        // Map each host:port combination to the servers that use it
        for (server_idx, server) in self.servers.iter().enumerate() {
            for &port in &server.ports {
                let key = (server.host.clone(), port);
                port_to_servers.entry(key).or_insert_with(Vec::new).push(server_idx);
            }
        }

        // Report conflicts where multiple servers use the same host:port
        for ((host, port), server_indices) in port_to_servers {
            if server_indices.len() > 1 {
                let server_names: Vec<String> = server_indices.iter()
                    .map(|&idx| {
                        self.servers[idx].server_name.as_deref()
                            .unwrap_or(&format!("Server {}", idx + 1))
                            .to_string()
                    })
                    .collect();

                eprintln!("⚠️  Port Conflict Detected: {}:{} is configured for multiple servers: [{}]",
                         host, port, server_names.join(", "));
                eprintln!("   This will be resolved using virtual hosting based on hostname.");
                eprintln!("   Ensure different server_name values are configured for proper routing.");
            }
        }
    }

    fn validate_duplicate_server_names(&self) {
        use std::collections::HashMap;

        // Group servers by their shared ports, then check for duplicate server names
        let mut port_to_server_names: HashMap<(String, u16), Vec<(usize, String)>> = HashMap::new();

        // Map each host:port to the server names that use it
        for (server_idx, server) in self.servers.iter().enumerate() {
            let server_name = server.server_name.as_deref()
                .unwrap_or(&format!("Server {}", server_idx + 1))
                .to_string();

            for &port in &server.ports {
                let key = (server.host.clone(), port);
                port_to_server_names.entry(key)
                    .or_insert_with(Vec::new)
                    .push((server_idx, server_name.clone()));
            }
        }

        // Check each port for duplicate server names
        for ((host, port), server_entries) in port_to_server_names {
            if server_entries.len() > 1 {
                // Multiple servers on same port - check for duplicate names
                let mut name_counts: HashMap<String, Vec<usize>> = HashMap::new();

                for (server_idx, server_name) in server_entries {
                    name_counts.entry(server_name)
                        .or_insert_with(Vec::new)
                        .push(server_idx);
                }

                for (server_name, server_indices) in name_counts {
                    if server_indices.len() > 1 {
                        eprintln!("🚨 Configuration Error: Multiple servers with same server_name '{}' on {}:{}",
                                 server_name, host, port);
                        eprintln!("   Servers affected: {:?}", server_indices.iter()
                            .map(|&idx| format!("Server {}", idx + 1))
                            .collect::<Vec<_>>());
                        eprintln!("   Virtual hosting requires unique server_name values for proper routing.");
                        eprintln!("   The first server with this name will handle all requests for '{}'", server_name);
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