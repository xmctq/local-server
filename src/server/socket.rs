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

    /// Create and bind sockets for all unique host:port combinations in config
    /// Multiple servers can share the same port for virtual hosting
    /// mio TcpListener is already non-blocking by default
    pub fn create_listeners(&mut self, config: &Config) -> Result<(), io::Error> {
        use std::collections::HashSet;

        let mut bound_addresses = HashSet::new();

        println!("\n🔗 Virtual Host Listeners:");
        println!("=========================");

        // Collect all unique host:port combinations across all servers
        let mut unique_listeners = Vec::new();
        for server_config in &config.servers {
            for &port in &server_config.ports {
                let addr_str = format!("{}:{}", server_config.host, port);
                if !bound_addresses.contains(&addr_str) {
                    unique_listeners.push((addr_str.clone(), server_config.host.clone(), port));
                    bound_addresses.insert(addr_str);
                }
            }
        }

        // Bind to each unique address
        let mut failed_binds = Vec::new();
        for (addr_str, host, port) in unique_listeners {
            match TcpListener::bind(addr_str.parse().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?) {
                Ok(listener) => {
                    self.listeners.push(listener);
                    println!("  ✅ Listening on {}:{}", host, port);
                },
                Err(e) => {
                    let reason = if e.kind() == io::ErrorKind::AddrInUse {
                        "already in use by external process"
                    } else if e.kind() == io::ErrorKind::PermissionDenied {
                        "permission denied"
                    } else {
                        "unknown error"
                    };
                    println!("  ❌ Failed to bind {}:{} ({})", host, port, reason);
                    failed_binds.push((host, port, reason));
                }
            }
        }

        // Print virtual host configuration
        println!("\n🔗 Virtual Host Routing:");
        println!("========================");
        for (i, server_config) in config.servers.iter().enumerate() {
            let default_name = format!("Virtual Host {}", i + 1);
            let server_name = server_config.server_name.as_deref()
                .unwrap_or(&default_name);

            let server_bound_ports: Vec<u16> = server_config.ports.iter()
                .filter(|&&port| {
                    let addr_str = format!("{}:{}", server_config.host, port);
                    bound_addresses.contains(&addr_str) &&
                    !failed_binds.iter().any(|(h, p, _)| h == &server_config.host && p == &port)
                })
                .copied()
                .collect();

            // Print virtual host configuration
            print!("  {} → ", server_name);
            if !server_bound_ports.is_empty() {
                let mut sorted_ports = server_bound_ports;
                sorted_ports.sort();
                print!("ports {}", sorted_ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", "));
            } else {
                print!("no active ports");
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