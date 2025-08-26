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
            for &port in &server_config.ports {
                let addr = format!("{}:{}", server_config.host, port);
                println!("Binding to {}", addr);
                
                let listener = TcpListener::bind(addr.parse().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?)?;
                
                self.listeners.push(listener);
            }
        }
        println!("✓ Created {} listeners", self.listeners.len());
        Ok(())
    }
}