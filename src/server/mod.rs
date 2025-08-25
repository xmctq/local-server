// TODO: Implement the main server logic
// - Single-threaded event loop using epoll (Linux) or equivalent
// - Handle multiple servers on different ports
// - Non-blocking I/O for all operations
// - Request timeout handling
// - Static file serving
// - Route matching and handling

use crate::config::Config;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream, SocketAddr};
use std::os::unix::io::{RawFd, AsRawFd};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const MAX_EVENTS: usize = 1024;
const BUFFER_SIZE: usize = 4096;

pub struct Server {
    config: Config,
    listeners: Vec<TcpListener>,
    epoll_fd: RawFd,
    connections: HashMap<RawFd, ClientConnection>,
}

struct ClientConnection {
    stream: TcpStream,
    addr: SocketAddr,
    buffer: Vec<u8>,
    bytes_read: usize,
}

impl Server {
    pub fn new(config: Config) -> Self {
        Server { config }
    }

    pub fn run(&mut self) -> Result<(), io::Error> {
        // TODO: Main server event loop
        // 1. Create sockets for each server:port combination
        // 2. Set up epoll/equivalent for non-blocking I/O
        // 3. Handle incoming connections
        // 4. Parse requests, route them, generate responses
        todo!("Implement server event loop")
    }
}