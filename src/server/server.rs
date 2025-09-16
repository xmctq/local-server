use super::connection::ClientConnection;
use super::event_manager::EventManager;
use super::routing;
use super::socket::SocketManager;
use crate::auth;
use crate::cgi::CgiHandler;
use crate::config::Config;
use crate::http::{HttpRequest, HttpResponse};
use mio::{Interest, Token};
use mio::net::TcpListener;
use std::collections::HashMap;
use std::io;

pub struct Server {
    config: Config,
    socket_manager: SocketManager,
    event_manager: EventManager,
    connections: HashMap<Token, ClientConnection>, // Active client connections
    listeners: Vec<TcpListener>,                   // Listen for new connections
    auth_manager: auth::AuthManager,               // Authentication manager
    cgi_handler: CgiHandler,                       // CGI execution handler
}

impl Server {
    pub fn new(config: Config) -> io::Result<Self> {
        let socket_manager = SocketManager::new();
        let event_manager = EventManager::new()?;

        Ok(Server {
            config,
            socket_manager,
            event_manager,
            connections: HashMap::new(),
            listeners: Vec::new(),
            auth_manager: auth::AuthManager::new(),
            cgi_handler: CgiHandler::new(),
        })
    }

    pub fn run(&mut self) -> Result<(), io::Error> {
        println!("🚀 Starting server...");

        // 1. Create listening sockets
        self.socket_manager.create_listeners(&self.config)?; // Bind listeners to ports from config

        // 2. Register listeners with event system
        self.setup_event_polling()?; // Add to mio Poll

        println!("✅ Server ready! Listening for connections...");

        // 3. Start main loop
        self.event_loop() // Wait for events and handle them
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
    fn event_loop(&mut self) -> Result<(), io::Error> {
        loop {
            // Wait for events (timeout after 1 second to allow periodic cleanup)
            let events = self.event_manager.wait_for_events(1000)?;

            for (token, readable, _writable, error) in events {
                if self.is_listener_token(token) {
                    // If from a listener → accept new connection
                    self.handle_new_connection(token)?;
                } else if error {
                    // If error → close connection
                    self.handle_connection_close(token);
                } else if readable {
                    // If ready to read → read data
                    self.handle_client_data(token)?;
                }
            }

            // Periodic cleanup of timed-out connections (every event loop iteration)
            self.cleanup_timed_out_connections();
        }
    }

    /// Clean up connections that have timed out
    fn cleanup_timed_out_connections(&mut self) {
        const TIMEOUT_SECONDS: u64 = 10;
        
        let mut timed_out_tokens = Vec::new();
        
        for (token, connection) in &self.connections {
            if connection.is_timed_out(TIMEOUT_SECONDS) {
                timed_out_tokens.push(*token);
            }
        }
        
        for token in timed_out_tokens {
            println!("Closing timed-out connection: {}", token.0);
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
                    let client_token = Token(1000 + self.connections.len());

                    // Register the client stream with event manager
                    self.event_manager
                        .register(&mut stream, client_token, Interest::READABLE)?;

                    // Create ClientConnection
                    let client_conn = ClientConnection::new(stream, addr)?;
                    self.connections.insert(client_token, client_conn);
                }
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                    // No more pending connections right now
                    break;
                }
                Err(e) => return Err(e),
            }
        }

        Ok(())
    }

    fn handle_client_data(&mut self, client_token: Token) -> Result<(), io::Error> {
        // 1Read request data from connection
        let request_status = if let Some(connection) = self.connections.get_mut(&client_token) {
            match connection.try_read() {
                Ok(true) => Some((connection.get_request_string(), connection.addr)), // Complete request received + client address
                Ok(false) => return Ok(()),                        // Partial request, wait for more
                Err(_) => None,                                    // Read error, close connection
            }
        } else {
            None // Connection not found
        };

        // Process request outside of borrow
        if let Some((Ok(request_bytes), client_addr)) = request_status {
            let will_close = match HttpRequest::parse(request_bytes.as_bytes()) {
                Ok(http_request) => {
                    // Determine if we should keep connection alive
                    let client_wants_close = http_request.headers.get("connection")
                        .map(|v| v.to_lowercase() == "close")
                        .unwrap_or(false);
                    
                    let connection_requests = self.connections.get(&client_token)
                        .map(|c| c.requests_handled)
                        .unwrap_or(0);
                    
                    let will_close = connection_requests >= 4 || client_wants_close; // Close after 5th request
                    
                    //  Route the request
                    let mut response = match routing::route_request(&http_request, &client_addr, &self.config, &mut self.auth_manager, &mut self.cgi_handler) {
                        Ok(resp) => resp,
                        Err(err) => {
                            println!("Routing error: {}", err);
                            HttpResponse::error(500, "Internal Server Error")
                        }
                    };

                    // Set correct Connection header
                    if will_close {
                        response.headers.insert("Connection".into(), "close".into());
                    } else {
                        response.headers.insert("Connection".into(), "keep-alive".into());
                    }

                    //  Send response
                    if let Some(connection) = self.connections.get_mut(&client_token) {
                        connection.send_response(&response.to_bytes())?;
                    }
                    
                    will_close // Return the decision
                }
                Err(err_msg) => {
                    // Different error codes based on the error type
                    let (status_code, status_message) = if err_msg.contains("directory traversal") {
                        (403, "Forbidden")
                    } else if err_msg.contains("URI too long") {
                        (414, "URI Too Long")
                    } else {
                        (400, "Bad Request")
                    };

                    println!("Failed to parse HTTP request: {}", err_msg);
                    if let Some(connection) = self.connections.get_mut(&client_token) {
                        let response = HttpResponse::error(status_code, status_message);
                        connection.send_response(&response.to_bytes())?;
                    }
                    
                    true // Close connection on parse error
                }
            };

            // HTTP/1.1 compatible connection management
            if let Some(connection) = self.connections.get_mut(&client_token) {
                connection.requests_handled += 1;
                
                // Use the same will_close decision from above
                if will_close {
                    self.handle_connection_close(client_token);
                } else {
                    // Reset for next request (limited Keep-Alive)
                    connection.buffer.clear();
                    connection.bytes_read = 0;
                    connection.request_complete = false;
                }
            }
        } else {
            // Read error or no data → close connection
            self.handle_connection_close(client_token);
        }

        Ok(())
    }

    /// Create a simple HTTP response (temporary - will be replaced with proper routing)
    fn create_simple_response(&self) -> String {
        let body = "<html><body><h1>Hello from Localhost Server!</h1><p>Server is working!</p></body></html>";
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
    }

    /// Send an error response
    fn send_error_response(
        &self,
        connection: &mut ClientConnection,
        code: u16,
        message: &str,
    ) -> Result<(), io::Error> {
        let body = format!("<html><body><h1>{} {}</h1></body></html>", code, message);
        let response = HttpResponse::error(code, &body);
        connection.send_response(&response.to_bytes())?;
        Ok(())
    }

    /// Clean up a connection that's being closed
    fn handle_connection_close(&mut self, client_token: Token) {
        if let Some(mut connection) = self.connections.remove(&client_token) {
            // println!("🔄 Request completed, closing connection token: {}", client_token.0);
            let _ = self.event_manager.deregister(&mut connection.stream);
            // TcpStream will be dropped automatically when ClientConnection is dropped
        }
    }
}
