use super::event_manager::EventManager;
use super::routing;
use super::socket::SocketManager;
use super::streaming_connection::StreamingConnection;
use crate::auth;
use crate::cgi::CgiHandler;
use crate::config::Config;
use crate::error::ErrorPages;
use crate::http::HttpResponse;
use mio::net::TcpListener;
use mio::{Interest, Token};
use std::collections::HashMap;
use std::io;

// Nginx-style timeout configuration (in seconds)
// These timeouts are implemented in StreamingConnection::is_timed_out()
// - keepalive_timeout: 75s  - Idle time between requests
// - client_body_timeout: 60s - Reading request headers/body
// - send_timeout: 60s - Sending response
const _KEEPALIVE_TIMEOUT: u64 = 75;  // Not directly used, implemented in StreamingConnection
const _READ_TIMEOUT: u64 = 60;       // Not directly used, implemented in StreamingConnection
const _WRITE_TIMEOUT: u64 = 60;      // Not directly used, implemented in StreamingConnection

// Aka the main server that manages virtual hosts, connections, and events
pub struct VirtualHostManager {
    config: Config,
    socket_manager: SocketManager,
    event_manager: EventManager,
    connections: HashMap<Token, StreamingConnection>, // Active client connections
    listeners: Vec<TcpListener>,                      // Listen for new connections
    auth_manager: auth::AuthManager,                  // Authentication manager
    cgi_handler: CgiHandler,                          // CGI execution handler
    next_token_id: usize,                             // Monotonic counter for unique tokens
}

impl VirtualHostManager {
    pub fn new(config: Config) -> io::Result<Self> {
        let socket_manager = SocketManager::new();
        let event_manager = EventManager::new()?;

        Ok(VirtualHostManager {
            config,
            socket_manager,
            event_manager,
            connections: HashMap::new(),
            listeners: Vec::new(),
            auth_manager: auth::AuthManager::new(),
            cgi_handler: CgiHandler::new(),
            next_token_id: 0,
        })
    }

    pub fn run(&mut self) -> Result<(), io::Error> {
        println!("🚀 Starting virtual host manager...");

        // Print server configuration details
        self.print_server_info();

        // 1. Create listening sockets
        self.socket_manager.create_listeners(&self.config)?; // Bind listeners to ports from config

        // 2. Register listeners with event system
        self.setup_event_polling()?; // Add to mio Poll

        println!("✅ Virtual host manager ready! Listening for connections...");

        // 3. Start main loop to wait for events and handle them
        self.event_loop() // ← Single-threaded event loop
    }

    /// Print detailed virtual host configuration information
    fn print_server_info(&self) {
        println!("\n📊 Virtual Host Configuration:");
        println!("==============================");
        println!(
            "Total virtual hosts configured: {}",
            self.config.servers.len()
        );

        for (i, server) in self.config.servers.iter().enumerate() {
            println!("\n🖥️  Virtual Host {} Configuration:", i + 1);
            println!(
                "   Server Name: {}",
                server.server_name.as_deref().unwrap_or("Default")
            );
            println!("   Host: {}", server.host);
            println!("   Ports: {:?}", server.ports);
            let max_body_size = server.client_max_body_size.unwrap_or(1024 * 1024);
            println!(
                "   Max Body Size: {} bytes ({:.2} MB)",
                max_body_size,
                max_body_size as f64 / (1024.0 * 1024.0)
            );

            if let Some(error_pages) = &server.error_pages {
                println!("   Custom Error Pages: {:?}", error_pages);
            }

            println!("   Routes ({}):", server.routes.len());
            for route in &server.routes {
                println!(
                    "     📁 {} -> {} (Methods: {:?})",
                    route.path,
                    route.root.as_deref().unwrap_or("N/A"),
                    route.methods
                );
                if let Some(index) = &route.index {
                    println!("        Index: {}", index);
                }
                if let Some(cgi_ext) = &route.cgi_extension {
                    println!("        CGI Extension: .{}", cgi_ext);
                    if let Some(cgi_path) = &route.cgi_path {
                        println!("        CGI Interpreter: {}", cgi_path);
                    }
                }
                if route.directory_listing.unwrap_or(false) {
                    println!("        Directory Listing: Enabled");
                }
            }
        }
        println!("\n========================\n");
    }

    /// Register all listening sockets with the event manager
    fn setup_event_polling(&mut self) -> Result<(), io::Error> {
        // Move listeners from socket_manager to server for mio registration
        self.listeners = std::mem::take(&mut self.socket_manager.listeners); // standard library function that replaces the value at a mutable reference with its default value, and returns the original value

        for (i, listener) in self.listeners.iter_mut().enumerate() {
            let token = Token(i);
            self.event_manager
                .register(listener, token, Interest::READABLE)?;
            println!("Added listener {} to event polling", token.0);
        }
        Ok(())
    }

    /// Main event loop: wait for events and handle them
    /// CRITICAL: Single poll() call per iteration handles ALL I/O events
    fn event_loop(&mut self) -> Result<(), io::Error> {
        loop {
            // === SINGLE POLL CALL ===
            // Wait for events (timeout after 1 second to allow periodic cleanup)
            // This ONE call detects: new connections, readable clients, writable clients
            let events = self.event_manager.wait_for_events(1000)?;

            // Process all events returned by the SINGLE poll call
            for (token, readable, writable, error) in events {
                if self.is_listener_token(token) {
                    // Listener socket ready → accept new connection(s)
                    if let Err(e) = self.handle_new_connection(token) {
                        println!("Error accepting connection: {}", e);
                    }
                } else if error {
                    // Error on client socket → close connection
                    println!("Error event on client token {}, closing connection", token.0);
                    self.handle_connection_close(token);
                } else {
                    // Client socket has activity
                    // Handle readable first, then writable (order matters for request/response flow)
                    
                    if readable {
                        // Socket is readable → perform ONE read operation
                        if let Err(e) = self.handle_client_read(token) {
                            // Read error → close connection
                            println!("Read error for client {}: {}", token.0, e);
                            self.handle_connection_close(token);
                            continue;
                        }
                    }
                    
                    if writable {
                        // Socket is writable → perform ONE write operation
                        if let Err(e) = self.handle_client_write(token) {
                            // Write error → close connection
                            println!("Write error for client {}: {}", token.0, e);
                            self.handle_connection_close(token);
                            continue;
                        }
                    }
                }
            }

            // Periodic cleanup of timed-out connections (every event loop iteration)
            self.cleanup_timed_out_connections();
        }
    }

    /// Clean up connections that have timed out
    /// Uses nginx-style timeouts based on connection state:
    /// - 75s for keep-alive (idle between requests)
    /// - 60s for reading request
    /// - 60s for writing response
    fn cleanup_timed_out_connections(&mut self) {
        let mut timed_out_tokens = Vec::new();

        for (token, connection) in &self.connections {
            if connection.is_timed_out() {
                timed_out_tokens.push(*token);
            }
        }

        if !timed_out_tokens.is_empty() {
            println!("🧹 Cleaning up {} timed-out connections", timed_out_tokens.len());
        }

        for token in timed_out_tokens {
            self.handle_connection_close(token);
        }
    }

    /// Check if this token belongs to one of our listening sockets
    fn is_listener_token(&self, token: Token) -> bool {
        token.0 < self.listeners.len()
    }

    /// Handle new incoming connection
    fn handle_new_connection(&mut self, listener_token: Token) -> Result<(), io::Error> {
        let listener_idx = listener_token.0;

        // Accept multiple connections in a loop to handle burst traffic
        loop {
            match self.listeners[listener_idx].accept() {
                Ok((mut stream, addr)) => {
                    println!("New connection from {}", addr);

                    // Check connection limits to prevent resource exhaustion
                    if self.connections.len() >= 5000 {
                        println!("Connection limit reached, rejecting new connection");
                        // Connection will be dropped automatically
                        continue;
                    }

                    // Generate new token for this client connection
                    let client_token = Token(1000 + self.next_token_id);
                    self.next_token_id = self.next_token_id.wrapping_add(1);

                    // Register the client stream with event manager
                    self.event_manager
                        .register(&mut stream, client_token, Interest::READABLE)?;

                    // Create StreamingConnection
                    let client_conn = StreamingConnection::new(stream, addr)?;
                    self.connections.insert(client_token, client_conn);
                }
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                    // No more pending connections right now so break
                    break;
                }
                Err(e) => return Err(e),
            }
        }

        Ok(())
    }

    /// Handle readable event on client socket
    /// CRITICAL: Performs exactly ONE read operation per call
    fn handle_client_read(&mut self, client_token: Token) -> Result<(), io::Error> {
        // Read and parse HTTP request from streaming connection
        let request_result = if let Some(connection) = self.connections.get_mut(&client_token) {
            // Get the server port this connection is on
            let server_port = connection
                .stream
                .local_addr()
                .map(|addr| addr.port())
                .unwrap_or(8080);

            // Find server config to get body size limit
            let server_config = self
                .config
                .servers
                .iter()
                .find(|srv| srv.ports.contains(&server_port))
                .unwrap_or(&self.config.servers[0]);

            let max_body_size = server_config.client_max_body_size;

            match connection.try_read_with_limit(max_body_size) {
                Ok(Some(http_request)) => {
                    Some((Ok(http_request), connection.addr)) // Complete request parsed
                }
                Ok(None) => {
                    // Partial request - reregister to ensure we get notified for more data
                    // This is critical for edge-triggered event systems (epoll/IOCP)
                    self.event_manager.reregister(
                        &mut connection.stream,
                        client_token,
                        Interest::READABLE
                    )?;
                    return Ok(()); // Wait for more data
                }
                Err(e) => {
                    // Only log errors that are not normal client disconnections
                    if e.kind() != io::ErrorKind::ConnectionAborted {
                        println!("Failed to parse HTTP request: {}", e);
                    }
                    Some((Err(e), connection.addr)) // Parse error, close connection
                }
            }
        } else {
            None // Connection not found
        };

        // Process request outside of borrow
        if let Some((Ok(http_request), client_addr)) = request_result {
            // Determine if we should keep connection alive
            let client_wants_close = http_request
                .headers
                .get("connection")
                .map(|v| v.to_lowercase() == "close")
                .unwrap_or(false);

            let connection_requests = self
                .connections
                .get(&client_token)
                .map(|c| c.requests_handled)
                .unwrap_or(0);

            let will_close = connection_requests >= 4 || client_wants_close; // Close after 5th request

            // Find server config using virtual host resolution (Host header + port)
            let server_port = self
                .connections
                .get(&client_token)
                .and_then(|conn| conn.stream.local_addr().ok())
                .map(|addr| addr.port())
                .unwrap_or(8080);

            // Extract Host header for virtual host matching
            let host_header = http_request
                .headers
                .get("host")
                .map(|s| s.as_str())
                .unwrap_or("");

            // Parse host header to separate hostname and port
            let (host_part, _) = if let Some(colon_pos) = host_header.find(':') {
                (
                    &host_header[..colon_pos],
                    Some(&host_header[colon_pos + 1..]),
                )
            } else {
                (host_header, None)
            };

            // Virtual host resolution:
            // 1. First try to match server_name against hostname from Host header
            // 2. If no match, find first server that listens on this port (default for this port)
            let server_config = self
                .config
                .servers
                .iter()
                .find(|srv| {
                    // Check if server_name matches the hostname from Host header
                    if let Some(ref server_name) = srv.server_name {
                        srv.ports.contains(&server_port)
                            && (server_name == host_header || server_name == host_part)
                    } else {
                        false
                    }
                })
                .or_else(|| {
                    // Fallback: first server that listens on this port
                    self.config
                        .servers
                        .iter()
                        .find(|srv| srv.ports.contains(&server_port))
                })
                .unwrap_or(&self.config.servers[0]);

            // Create ErrorPages instance for this server config
            let mut error_pages = ErrorPages::new();
            if let Some(custom_pages) = &server_config.error_pages {
                error_pages.load_custom_pages(custom_pages);
            }

            //  Route the request using the selected server config
            let mut response = match routing::route_request(
                &http_request,
                &client_addr,
                server_config,
                &mut self.auth_manager,
                &mut self.cgi_handler,
                &error_pages,
            ) {
                Ok(resp) => resp,
                Err(err) => {
                    println!("Routing error: {}", err);
                    HttpResponse::error_with_pages(500, "Internal Server Error", &error_pages)
                }
            };

            // Set correct Connection header (only if not already set by response)
            let response_wants_close = response.headers.get("connection")
                .map(|v| v.to_lowercase() == "close")
                .unwrap_or(false);
            
            let final_will_close = will_close || response_wants_close;
            
            if response.headers.get("connection").is_none() {
                // Response didn't specify Connection header, set based on our logic
                if final_will_close {
                    response.headers.insert("Connection".into(), "close".into());
                } else {
                    response.headers.insert("Connection".into(), "keep-alive".into());
                }
            }

            // Queue response for sending (non-blocking write)
            if let Some(connection) = self.connections.get_mut(&client_token) {
                // Add response to write buffer
                let response_bytes = response.to_bytes();
                connection.queue_response(&response_bytes);
                
                // Mark for close if needed (respect response's Connection header)
                connection.close_after_write = final_will_close;
                
                // Reregister socket to monitor for WRITABLE events
                // Now poll will notify us when socket is ready to write
                self.event_manager.reregister(
                    &mut connection.stream,
                    client_token,
                    Interest::READABLE | Interest::WRITABLE
                )?;
            }
        } else if let Some((Err(err), _client_addr)) = request_result {
            // This handles parsing errors
            // 1. Malformed HTTP request → 400 Bad Request
            // 2. Request body too large → 413 Payload Too Large
            // 3. URI too long → 414 URI Too Long
            // 4. Directory traversal attempt → 403 Forbidden
            // 5. Connection aborted → Clean close (no error response)

            // Handle parsing errors - but skip normal client disconnections
            if err.kind() == io::ErrorKind::ConnectionAborted {
                // Normal client disconnection - just close connection quietly
                self.handle_connection_close(client_token);
            } else {
                // Actual parsing errors with proper HTTP status codes
                let (status_code, status_message) =
                    if err.to_string().contains("directory traversal") {
                        (403, "Forbidden")
                    } else if err.to_string().contains("URI too long") {
                        (414, "URI Too Long")
                    } else if err.to_string().contains("Request body too large") {
                        (413, "Payload Too Large")
                    } else {
                        (400, "Bad Request")
                    };

                println!("Failed to parse HTTP request: {}", err);
                if let Some(connection) = self.connections.get_mut(&client_token) {
                    let response = HttpResponse::error(status_code, status_message);
                    // Queue error response for sending
                    connection.queue_response(&response.to_bytes());
                    // Always close after error response
                    connection.close_after_write = true;
                    
                    // Reregister for write events to send error response
                    if let Err(e) = self.event_manager.reregister(
                        &mut connection.stream,
                        client_token,
                        Interest::READABLE | Interest::WRITABLE
                    ) {
                        println!("Failed to reregister socket: {}", e);
                        self.handle_connection_close(client_token);
                        return Ok(());
                    }
                    // Connection will be closed after error response is sent
                } else {
                    self.handle_connection_close(client_token);
                }
            }
        }

        // Note: HTTP/1.1 connection management is now handled above in the streaming logic

        Ok(())
    }

    /// Handle writable event on client socket
    /// CRITICAL: Performs exactly ONE write operation per call
    fn handle_client_write(&mut self, client_token: Token) -> Result<(), io::Error> {
        let should_close;
        let should_reset;
        let needs_more_writes;

        // Try to write buffered data
        if let Some(connection) = self.connections.get_mut(&client_token) {
            // Check if there's data to write
            if !connection.has_pending_writes() {
                // No pending writes - shouldn't happen but handle gracefully
                return Ok(());
            }

            // Perform ONE write operation
            match connection.try_write() {
                Ok(true) => {
                    // All data written successfully
                    // Check if connection should be closed
                    should_close = connection.close_after_write;
                    should_reset = !should_close; // Reset for keep-alive if not closing
                    needs_more_writes = false;
                }
                Ok(false) => {
                    // Partial write - more data to send
                    // Keep monitoring for writable events
                    should_close = false;
                    should_reset = false;
                    needs_more_writes = true;
                }
                Err(e) => {
                    // Write error - close connection
                    println!("Write error for client {}: {}", client_token.0, e);
                    return Err(e);
                }
            }
        } else {
            // Connection not found
            return Ok(());
        }

        // Handle post-write actions
        if should_close {
            // All data sent, close connection
            self.handle_connection_close(client_token);
        } else if should_reset {
            // All data sent, reset for keep-alive
            if let Some(connection) = self.connections.get_mut(&client_token) {
                connection.reset();
                // Reregister for read-only events (wait for next request)
                self.event_manager.reregister(
                    &mut connection.stream,
                    client_token,
                    Interest::READABLE
                )?;
            }
        } else if needs_more_writes {
            // More data to write, keep WRITABLE interest
            // Socket already registered for READABLE | WRITABLE, no change needed
        }

        Ok(())
    }

    /// Clean up a connection that's being closed
    fn handle_connection_close(&mut self, client_token: Token) {
        if let Some(mut connection) = self.connections.remove(&client_token) {
            let _ = self.event_manager.deregister(&mut connection.stream);
            // TcpStream will be dropped automatically when ClientConnection is dropped
        }
    }
}
