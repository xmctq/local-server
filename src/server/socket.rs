use crate::config::Config;
use mio::net::TcpListener;
use std::io;

/// Handles socket creation and binding for multiple host:port combinations
pub struct SocketManager {
    pub listeners: Vec<TcpListener>,
}

impl SocketManager {
    pub fn new() -> Self {
        Self {
            listeners: Vec::new(),
        }
    }

    /// Create and bind sockets for all host:port combinations in config
    /// mio TcpListener is already non-blocking by default
    pub fn create_listeners(&mut self, config: &Config) -> Result<(), io::Error> {
        use std::collections::HashSet;

        let mut bound_ports = HashSet::new();

        println!("\n🔗 Port Assignments:");
        println!("====================");

        for (i, server_config) in config.servers.iter().enumerate() {
            let default_name = format!("Virtual Host {}", i + 1);
            let server_name = server_config.server_name.as_deref()
                .unwrap_or(&default_name);

            let mut server_bound_ports = Vec::new();
            let mut server_failed_ports = Vec::new();

            for &port in &server_config.ports {
                let addr = format!("{}:{}", server_config.host, port);

                if bound_ports.contains(&port) {
                    // Port already bound by previous virtual host
                    server_failed_ports.push((port, "already taken by previous virtual host"));
                } else {
                    match TcpListener::bind(addr.parse().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?) {
                        Ok(listener) => {
                            self.listeners.push(listener);
                            bound_ports.insert(port);
                            server_bound_ports.push(port);
                        },
                        Err(e) => {
                            let reason = if e.kind() == io::ErrorKind::AddrInUse {
                                "already in use by external process"
                            } else if e.kind() == io::ErrorKind::PermissionDenied {
                                "permission denied"
                            } else {
                                "unknown error"
                            };
                            server_failed_ports.push((port, reason));
                        }
                    }
                }
            }

            // Print results for this virtual host
            print!("  {} → ", server_name);
            if !server_bound_ports.is_empty() {
                server_bound_ports.sort();
                print!("ports {}", server_bound_ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", "));
            }
            if !server_failed_ports.is_empty() {
                if !server_bound_ports.is_empty() {
                    print!(" | ");
                }
                let failed_list: Vec<String> = server_failed_ports.iter()
                    .map(|(port, reason)| format!("{} ({})", port, reason))
                    .collect();
                print!("FAILED: {}", failed_list.join(", "));
            }
            println!();
        }

        if self.listeners.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::AddrNotAvailable,
                "Unable to bind to any of the specified ports"
            ));
        }

        println!("\n✅ {} listeners active", self.listeners.len());

        Ok(())
    }
}