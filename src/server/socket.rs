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

        for server_config in &config.servers {
            // Try to bind to all specified ports
            for &port in &server_config.ports {
                let addr = format!("{}:{}", server_config.host, port);
                println!("Binding to {}", addr);
                match TcpListener::bind(addr.parse().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?) {
                    Ok(listener) => {
                        self.listeners.push(listener);
                        println!("✓ Successfully bound to {}", addr);
                    },
                    Err(e) => {
                        // If address in use, print warning but continue with other ports
                        if let Some(98) = e.raw_os_error() { // EADDRINUSE on Unix-like systems
                            println!("⚠️  Port {} is unavailable (already in use)", port);
                        } else if e.kind() == io::ErrorKind::AddrInUse {
                            println!("⚠️  Port {} is unavailable (already in use)", port);
                        } else if e.kind() == io::ErrorKind::PermissionDenied {
                            println!("⚠️  Port {} is unavailable (permission denied)", port);
                        } else {
                            println!("⚠️  Port {} is unavailable ({})", port, e);
                        }
                        // Continue to try other ports instead of failing completely
                        continue;
                    }
                }
            }
        }

        if self.listeners.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::AddrNotAvailable,
                "Unable to bind to any of the specified ports"
            ));
        }

        println!("✓ Created {} listeners", self.listeners.len());
        Ok(())
    }
}