/*
Cross-platform event-driven I/O using mio
- Uses epoll on Linux/WSL
- Uses IOCP on Windows  
- Uses kqueue on macOS
*/

use mio::{Events, Interest, Poll, Token};
use std::io;
use std::time::Duration;

const MAX_EVENTS: usize = 1024;

/// Cross-platform wrapper around mio for event-driven I/O
pub struct EventManager {
    poll: Poll,
    events: Events,
}

impl EventManager {
    pub fn new() -> io::Result<Self> {
        let poll = Poll::new()?;
        let events = Events::with_capacity(MAX_EVENTS);
        
        Ok(Self {
            poll,
            events,
        })
    }

    /// Register a mio source for monitoring
    pub fn register<S>(&mut self, source: &mut S, token: Token, interest: Interest) -> io::Result<()>
    where
        S: mio::event::Source,
    {
        self.poll.registry().register(source, token, interest)
    }

    /// Reregister a mio source with different interest (e.g., add WRITABLE interest)
    pub fn reregister<S>(&mut self, source: &mut S, token: Token, interest: Interest) -> io::Result<()>
    where
        S: mio::event::Source,
    {
        self.poll.registry().reregister(source, token, interest)
    }

    /// Deregister a mio source
    pub fn deregister<S>(&mut self, source: &mut S) -> io::Result<()>
    where
        S: mio::event::Source,
    {
        self.poll.registry().deregister(source)
    }

    /// Wait for events on monitored sources - Returns vector of (token, readable, writable, error) tuples
    pub fn wait_for_events(&mut self, timeout_ms: i32) -> io::Result<Vec<(Token, bool, bool, bool)>> {
        
        // timeout_ms: How long to wait in milliseconds; -1 means wait unlimitedly
        let timeout = if timeout_ms < 0 {
            None
        } else {
            Some(Duration::from_millis(timeout_ms as u64))
        };

        // This uses epoll (Linux) / kqueue (macOS) / IOCP (Windows)
        self.poll.poll(&mut self.events, timeout)?; // call poll to wait for events
        
        let mut ready_events = Vec::new();
        
        // Process each event and extract its token and readiness
        for event in self.events.iter() {
            let token = event.token();
            let readable = event.is_readable();
            let writable = event.is_writable();
            let error = event.is_error();
            
            ready_events.push((token, readable, writable, error));
        }
        
        // Returns which sockets have activity
        // Returns a list of (Token, bool, bool, bool) - (token, readable, writable, error)
        Ok(ready_events)
    }

}

