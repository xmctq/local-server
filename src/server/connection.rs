use mio::net::TcpStream;
use std::net::SocketAddr;
use std::io::{self, Read, Write};
use std::time::Instant;

const BUFFER_SIZE: usize = 4096; // 4KB buffer size

/// Represents an active client connection
pub struct ClientConnection {
    pub stream: TcpStream, // TCP connection to a client (like a pipe to talk to the client).
    pub addr: SocketAddr, // Client's socket address (ip:port).
    pub buffer: Vec<u8>,
    pub bytes_read: usize, // track how many bytes we've read
    pub request_complete: bool, // flag to indicate if we've read a full HTTP request
    pub created_at: Instant, // timestamp for timeout handling
    pub requests_handled: u32, // count of requests handled on this connection
}

impl ClientConnection {
    pub fn new(stream: TcpStream, addr: SocketAddr) -> io::Result<Self> {
        // mio TcpStream is already non-blocking by default
        
        Ok(Self {
            stream,
            addr,
            buffer: Vec::with_capacity(BUFFER_SIZE), // Create a new empty vector, but pre-allocate memory for size elements
            bytes_read: 0,
            request_complete: false,
            created_at: Instant::now(),
            requests_handled: 0,
        })
    }

    /// Check if this connection has timed out
    pub fn is_timed_out(&self, timeout_secs: u64) -> bool {
        self.created_at.elapsed().as_secs() > timeout_secs
    }

    /// Try to read more data from the client
    /// Returns Ok(true) if request is complete, Ok(false) if need more data
    pub fn try_read(&mut self) -> io::Result<bool> {
        let mut temp_buf = [0u8; BUFFER_SIZE];
        
        match self.stream.read(&mut temp_buf) { // Attempts to read data from the socket into the temporary buffer.
            Ok(0) => {
                // Client closed connection
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Client disconnected"));
            }
            Ok(n) => {
                self.buffer.extend_from_slice(&temp_buf[..n]); // Append the newly read data to the main buffer
                self.bytes_read += n; 
                
                // Check if we have a complete HTTP request (ends with \r\n\r\n)
                if self.buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                    self.request_complete = true;
                    return Ok(true);
                }
                
                Ok(false) // Need more data
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                // No data available right now, try again later
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    /// Send response data to client
    pub fn send_response(&mut self, data: &[u8]) -> io::Result<usize> {
        self.stream.write(data)
    }

    /// Get the current request data as a string
    pub fn get_request_string(&self) -> Result<String, std::string::FromUtf8Error> {
        String::from_utf8(self.buffer.clone())
    }
}