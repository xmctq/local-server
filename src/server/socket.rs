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
            // Only use the first port in the list
            if let Some(&orig_port) = server_config.ports.first() {
                let mut port = orig_port;
                loop {
                    let addr = format!("{}:{}", server_config.host, port);
                    println!("Binding to {}", addr);
                    match TcpListener::bind(addr.parse().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?) {
                        Ok(listener) => {
                            self.listeners.push(listener);
                            if port != orig_port {
                                println!("Port {} was in use, using {} instead", orig_port, port);
                            }
                            break;
                        },
                        Err(e) => {
                            // If address in use, try next port
                            if let Some(98) = e.raw_os_error() {
                                println!("Port {} in use, trying {}", port, port + 1);
                                port += 1;
                                continue;
                            } else {
                                return Err(e);
                            }
                        }
                    }
                }
            }
        }
        println!("✓ Created {} listeners", self.listeners.len());
        Ok(())
    }
}