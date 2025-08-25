use crate::config::Config;
use super::socket::SocketManager;
use super::connection::ClientConnection;
use super::epoll::{EpollManager, EPOLLIN, EPOLLERR, EPOLLHUP};
use super::file_server::FileServer;

// TODO: INTEGRATION POINT - Add teammate's HTTP parsing imports here
// use crate::http::request::HttpRequest;
// use crate::http::response::HttpResponse;

use std::io;
use std::collections::HashMap;
use std::os::unix::io::{RawFd, AsRawFd};

pub struct Server {
    config: Config,
    socket_manager: SocketManager,
    epoll_manager: EpollManager,
    connections: HashMap<RawFd, ClientConnection>,
}

impl Server {
    pub fn new(config: Config) -> io::Result<Self> {
        let socket_manager = SocketManager::new();
        let epoll_manager = EpollManager::new()?;
        
        Ok(Server { 
            config,
            socket_manager,
            epoll_manager,
            connections: HashMap::new(),
        })
    }

    pub fn run(&mut self) -> Result<(), io::Error> {
        println!("🚀 Starting server...");
        
        // Step 1: Create sockets for each server:port combination ✓
        self.socket_manager.create_listeners(&self.config)?;
        
        // Step 2: Set up epoll for non-blocking I/O ✓
        self.setup_epoll()?;
        
        println!("✅ Server ready! Listening for connections...");
        
        // Step 3: Main event loop - Handle incoming connections ✓
        self.event_loop()
    }

    /// Add all listening sockets to epoll for monitoring
    fn setup_epoll(&mut self) -> Result<(), io::Error> {
        for listener in &self.socket_manager.listeners {
            let fd = listener.as_raw_fd();
            self.epoll_manager.add_fd(fd, EPOLLIN)?;
            println!("Added listener fd {} to epoll", fd);
        }
        Ok(())
    }

    /// Main event loop: wait for events and handle them
    fn event_loop(&mut self) -> Result<(), io::Error> {
        loop {
            // Wait for events (timeout after 1 second to allow periodic cleanup)
            let events = self.epoll_manager.wait_for_events(1000)?;
            
            for (fd, event_mask) in events {
                if self.is_listener_fd(fd) {
                    // If from a listener → accept new connection
                    self.handle_new_connection(fd)?;

                } else if event_mask & (EPOLLERR | EPOLLHUP) != 0 {
                    // If error/hangup → close connection
                    self.handle_connection_close(fd);

                } else if event_mask & EPOLLIN != 0 {
                    // If ready to read → read data
                    self.handle_client_data(fd)?;
                }
            }
        }
    }

    /// Check if this fd belongs to one of our listening sockets
    fn is_listener_fd(&self, fd: RawFd) -> bool {
        self.socket_manager.listeners.iter()
            .any(|listener| listener.as_raw_fd() == fd)
    }

    /// Handle new incoming connection
    fn handle_new_connection(&mut self, listener_fd: RawFd) -> Result<(), io::Error> {

        // Find the listener that corresponds to this fd
        let listener = self.socket_manager.listeners.iter()
            .find(|l| l.as_raw_fd() == listener_fd)
            .expect("Listener not found for fd");

        // Accept the new connection
        match listener.accept() {
            Ok((stream, addr)) => {
                let client_fd = stream.as_raw_fd();
                println!("New connection from {} (fd: {})", addr, client_fd);
                
                // Create ClientConnection and add to epoll
                let client_conn = ClientConnection::new(stream, addr)?;
                self.epoll_manager.add_fd(client_fd, EPOLLIN)?;
                self.connections.insert(client_fd, client_conn);
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                // No pending connections right now, that's ok
            }
            Err(e) => return Err(e),
        }
        
        Ok(())
    }

    /// Handle data from existing client connection
    fn handle_client_data(&mut self, client_fd: RawFd) -> Result<(), io::Error> {
        // First, try to read data and get request if complete (without holding the borrow)
        let request_status = if let Some(connection) = self.connections.get_mut(&client_fd) {
            match connection.try_read() {
                Ok(true) => Some(connection.get_request_string()), // Request complete
                Ok(false) => return Ok(()), // Need more data, keep connection open
                Err(_) => None, // Error reading, will close connection
            }
        } else {
            None // Connection not found, will close it
        };
        
        // Now process the request (no conflicting borrows)
        match request_status {
            Some(Ok(request_str)) => {
                // TODO: INTEGRATION POINT - Replace this entire block with HTTP parsing
                // 1. Parse the HTTP request using teammate's code:
                //    let http_request = match HttpRequest::parse(&request_str) {
                //        Ok(req) => req,
                //        Err(_) => {
                //            // Send 400 Bad Request and close connection
                //            self.send_error_and_close(client_fd, 400, "Bad Request");
                //            return Ok(());
                //        }
                //    };
                //
                // 2. Route the request based on config:
                //    let response = self.route_request(&http_request)?;
                //
                // 3. Send the response:
                //    if let Some(connection) = self.connections.get_mut(&client_fd) {
                //        connection.send_response(response.as_bytes())?;
                //    }

                // TEMPORARY: Simple response until HTTP parsing is ready
                let response = self.create_simple_response();
                
                if let Some(connection) = self.connections.get_mut(&client_fd) {
                    println!("Processing request from {} - RAW REQUEST: {}", connection.addr, request_str.lines().next().unwrap_or(""));
                    connection.send_response(response.as_bytes())?;
                }
            }
            Some(Err(_)) => {
                // Bad request data - create error response outside the borrow
                let body = "<html><body><h1>400 Bad Request</h1></body></html>";
                let error_response = format!(
                    "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                
                if let Some(connection) = self.connections.get_mut(&client_fd) {
                    connection.send_response(error_response.as_bytes())?;
                }
            }
            None => {
                // Error reading or connection not found, will close below
            }
        }
        
        // Close connection after processing (HTTP/1.0 style for now)
        self.handle_connection_close(client_fd);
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
    // 
    // /// Route an HTTP request based on config and return appropriate response
    // fn route_request(&self, request: &HttpRequest) -> Result<String, io::Error> {
    //     // 1. Find matching server config based on Host header
    //     // 2. Find matching route based on path and method
    //     // 3. Handle different route types:
    //     //    - Static files: use FileServer::serve_file()
    //     //    - CGI: execute script and return output  
    //     //    - Redirects: return 301/302 response
    //     //    - Upload: handle file upload to specified directory
    //     // 4. Return HttpResponse::to_string()
    // }
    //
    // /// Send error response and close connection
    // fn send_error_and_close(&mut self, client_fd: RawFd, code: u16, message: &str) {
    //     let response = HttpResponse::error(code, message).to_string();
    //     if let Some(connection) = self.connections.get_mut(&client_fd) {
    //         let _ = connection.send_response(response.as_bytes());
    //     }
    //     self.handle_connection_close(client_fd);
    // }

    /// Send an error response
    fn send_error_response(&self, connection: &mut ClientConnection, code: u16, message: &str) -> Result<(), io::Error> {
        let body = format!("<html><body><h1>{} {}</h1></body></html>", code, message);
        let response = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            code, message, body.len(), body
        );
        connection.send_response(response.as_bytes())?;
        Ok(())
    }

    /// Clean up a connection that's being closed
    fn handle_connection_close(&mut self, client_fd: RawFd) {
        if let Some(_) = self.connections.remove(&client_fd) {
            println!("❌ Closing connection fd: {}", client_fd);
            let _ = self.epoll_manager.remove_fd(client_fd);
            // TcpStream will be dropped automatically when ClientConnection is dropped
        }
    }
}