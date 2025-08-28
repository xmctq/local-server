use super::connection::ClientConnection;
use super::event_manager::EventManager;
use super::socket::SocketManager;
use crate::config::Config;
use crate::http::{HttpRequest, HttpResponse};
use super::file_server::FileServer;
use mio::{Interest, Token};

// TODO: INTEGRATION POINT - Add teammate's HTTP parsing imports here
// use crate::http::request::HttpRequest;
// use crate::http::response::HttpResponse;

use mio::net::TcpListener;
use std::collections::HashMap;
use std::io;

pub struct Server {
    config: Config,
    socket_manager: SocketManager,
    event_manager: EventManager,
    connections: HashMap<Token, ClientConnection>, // Active client connections
    listeners: Vec<TcpListener>,                   // Listen for new connections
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
        }
    }

    /// Check if this token belongs to one of our listening sockets
    fn is_listener_token(&self, token: Token) -> bool {
        token.0 < self.listeners.len()
    }

    /// Handle new incoming connection
    fn handle_new_connection(&mut self, listener_token: Token) -> Result<(), io::Error> {
        let listener_idx = listener_token.0;

        // Accept the new connection
        match self.listeners[listener_idx].accept() {
            Ok((mut stream, addr)) => {
                println!("New connection from {}", addr);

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
                // No pending connections right now, that's ok
            }
            Err(e) => return Err(e),
        }

        Ok(())
    }

    /// Handle data from existing client connection
//     fn handle_client_data(&mut self, client_token: Token) -> Result<(), io::Error> {
//         // First, try to read data and get request if complete (without holding the borrow)
//         let request_status = if let Some(connection) = self.connections.get_mut(&client_token) {
//             match connection.try_read() {
//                 Ok(true) => Some(connection.get_request_string()), // Request complete
//                 Ok(false) => return Ok(()), // Need more data, keep connection open
//                 Err(_) => None,             // Error reading, will close connection
//             }
//         } else {
//             None // Connection not found, will close it
//         };

//         // Now process the request (no conflicting borrows)
//         match request_status {
//             Some(Ok(request_str)) => {
//                 // TODO: INTEGRATION POINT - Replace this entire block with HTTP parsing
//                 // 1. Parse the HTTP request using teammate's code:
//                 //    let http_request = match HttpRequest::parse(&request_str) {
//                 //        Ok(req) => req,
//                 //        Err(_) => {
//                 //            // Send 400 Bad Request and close connection
//                 //            self.send_error_and_close(client_fd, 400, "Bad Request");
//                 //            return Ok(());
//                 //        }
//                 //    };
//                 //
//                 // 2. Route the request based on config:
//                 //    let response = self.route_request(&http_request)?;
//                 //
//                 // 3. Send the response:
//                 //    if let Some(connection) = self.connections.get_mut(&client_fd) {
//                 //        connection.send_response(response.as_bytes())?;
//                 //    }

//                 // TEMPORARY: Simple response until HTTP parsing is ready
//                 // let response = self.create_simple_response();

//                 // if let Some(connection) = self.connections.get_mut(&client_token) {
//                 //     println!(
//                 //         "Processing request from {} - RAW REQUEST: {}",
//                 //         connection.addr,
//                 //         request_str.lines().next().unwrap_or("")
//                 //     );
//                 //     connection.send_response(response.as_bytes())?;
//                 // }

//                 if let Some(connection) = self.connections.get_mut(&client_token) {
//                 println!(
//                 "Processing request from {} - RAW REQUEST: {}",
//                 connection.addr,
//                 request_str.lines().next().unwrap_or("")
//                 );

//                 // Create a proper 200 OK response with HTML body
//                 let body = b"<html><body><h1>Hello from Localhost Server!</h1><p>Server is working!</p></body></html>".to_vec();
//                 let response = HttpResponse::ok(body);

//                 connection.send_response(&response.to_bytes())?;
// }
//             }
//             Some(Err(_)) => {
//                 // Bad request data - create error response outside the borrow
//                 let body = "<html><body><h1>400 Bad Request</h1></body></html>";
//                 let error_response = format!(
//                     "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
//                     body.len(),
//                     body
//                 );

//                 if let Some(connection) = self.connections.get_mut(&client_token) {
//                     connection.send_response(error_response.as_bytes())?;
//                 }
//             }
//             None => {
//                 // Error reading or connection not found, will close below
//             }
//         }

//         // Close connection after processing (HTTP/1.0 style for now)
//         self.handle_connection_close(client_token);
//         Ok(())
//     }

fn handle_client_data(&mut self, client_token: Token) -> Result<(), io::Error> {
    // Read data from connection
    let request_status = if let Some(connection) = self.connections.get_mut(&client_token) {
        match connection.try_read() {
            Ok(true) => Some(connection.get_request_string()), // request complete
            Ok(false) => return Ok(()), // need more data
            Err(_) => None,             // read error, will close connection
        }
    } else {
        None // connection not found
    };

    // Process request
    match request_status {
        Some(Ok(request_str)) => {
            // Parse the HTTP request
            let http_request = match HttpRequest::parse(request_str.as_bytes()) {
                Ok(req) => req,
                Err(err_msg) => {
                    // Invalid request → 400 Bad Request
                    if let Some(conn) = self.connections.get_mut(&client_token) {
                        let _ = HttpResponse::error(400, &format!("<html><body><h1>400 Bad Request</h1><p>{}</p></body></html>", err_msg));
                        let response = HttpResponse::error(400, &format!("<html><body><h1>400 Bad Request</h1><p>{}</p></body></html>", err_msg));
                        let _ = conn.send_response(&response.to_bytes());
                    }
                    self.handle_connection_close(client_token);
                    return Ok(());
                }
            };

            // Route request based on config (stub for now)
            // TODO: implement route_request() for real static/CGI handling
            let body = b"<html><body><h1>Hello from Localhost Server!</h1><p>Server is working!</p></body></html>";
            let response = HttpResponse::ok(body, "text/html");

            if let Some(conn) = self.connections.get_mut(&client_token) {
                println!(
                    "Processing request from {} - {} {}",
                    conn.addr,
                    http_request.method.as_str(),
                    http_request.uri
                );
                conn.send_response(&response.to_bytes())?;
            }
        }
        Some(Err(_)) => {
            // Raw read error → 400 Bad Request
            if let Some(conn) = self.connections.get_mut(&client_token) {
                let response = HttpResponse::error(400, "<html><body><h1>400 Bad Request</h1></body></html>");
                conn.send_response(&response.to_bytes())?;
            }
        }
        None => {
            // Connection not found or read error → just close
        }
    }

    // Close connection after processing
    self.handle_connection_close(client_token);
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

    // TODO: INTEGRATION POINT - Add these methods when HTTP parsing is ready 
    /// Route an HTTP request and return an HttpResponse
    pub fn route_request(&self, request: &HttpRequest) -> Result<HttpResponse, io::Error> {
        // 1️⃣ Find matching server config based on Host header
        let host_header = request.headers.get("host").map(|s| s.as_str()).unwrap_or("");
        let server_config = self.config.servers.iter()
            .find(|srv| srv.host == host_header)
            .unwrap_or(&self.config.servers[0]); // default to first server

        // 2️⃣ Find matching route
        let route = server_config.routes.iter().find(|route| {
            // Check path prefix match
            request.uri.starts_with(&route.path)
            // Check allowed method
            && route.methods.as_ref().map_or(true, |methods| methods.iter().any(|m| m.eq_ignore_ascii_case(request.method.as_str())))
        });

        if let Some(route) = route {
            // 3️⃣ Handle redirects
            if let Some(target) = &route.redirect {
                let response = HttpResponse::redirect(target);
                return Ok(response);
            }

            // 4️⃣ Serve static files if root is set
            if let Some(root) = &route.root {
                // Compute file path
                let mut file_path = &request.uri[route.path.len()..];
                if file_path.is_empty() || file_path == "/" {
                    file_path = route.index.as_deref().unwrap_or("index.html");
                }

                match FileServer::serve_file(root, file_path) {
                    Ok((contents, mime_type)) => {
                        let response = HttpResponse::ok(&contents, &mime_type);
                        return Ok(response);
                    }
                    Err(err) => {
                        // Map common errors to proper HTTP status
                        let code = match err.kind() {
                            io::ErrorKind::NotFound => 404,
                            io::ErrorKind::PermissionDenied => 403,
                            _ => 500,
                        };
                        return Ok(HttpResponse::error(code, &format!("{}", err)));
                    }
                }
            }

            // TODO: Placeholder for CGI handling (later)
        }

        // 5️⃣ No matching route → 404
        Ok(HttpResponse::error(404, "Not Found"))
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
            println!("❌ Closing connection token: {}", client_token.0);
            let _ = self.event_manager.deregister(&mut connection.stream);
            // TcpStream will be dropped automatically when ClientConnection is dropped
        }
    }
}
