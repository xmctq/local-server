# I/O Multiplexing Architecture - Audit Documentation

## Overview

This server implements a **proper I/O multiplexing architecture** using a single `epoll`/`kqueue`/`IOCP` call (via `mio`) to handle all network events. This document answers all audit questions.

---

## Architecture Changes

### What Was Done

1. **Single Event Loop with ONE poll() call**
   - Location: `src/server/server.rs` - `event_loop()` function
   - One `poll()` call per iteration monitors ALL sockets (listeners + clients)
   - Returns events for: new connections, readable clients, writable clients

2. **Separate Read/Write Buffers**
   - **Read Buffer** (`buffer: Vec<u8>`): Accumulates incoming request data
   - **Write Buffer** (`write_buffer: Vec<u8>`): Holds outgoing response data
   - **Why Both?**: Different directions of data flow, different timing

3. **Non-Blocking I/O**
   - All sockets set to non-blocking mode (via `mio`)
   - One read operation per readable event
   - One write operation per writable event

4. **Proper Error Handling**
   - All I/O return values checked
   - Clients removed on errors
   - WouldBlock handled correctly

---

## Audit Questions & Answers

### Q1: Which function was used for I/O Multiplexing and how does it work?

**Answer:**
- **Function**: `mio::Poll::poll()` (wraps `epoll` on Linux, `kqueue` on macOS, `IOCP` on Windows)
- **Location**: `src/server/event_manager.rs` line 58

```rust
self.poll.poll(&mut self.events, timeout)?; // Single poll call
```

**How it works:**
1. Registers all sockets (listeners + clients) with the poll instance
2. Makes ONE system call that waits for events on ANY registered socket
3. Returns which sockets are ready for reading/writing
4. We process each ready socket exactly once per poll cycle

---

### Q2: Is the server using only one select (or equivalent) to read client requests and write answers?

**Answer:** ✅ **YES**

**Proof:**
- `src/server/server.rs` - `event_loop()` function (lines ~133-180)
- Single `wait_for_events()` call per iteration
- This ONE call detects:
  - New connections (listener readable)
  - Client data ready to read (client readable)
  - Client socket ready for writing (client writable)

```rust
fn event_loop(&mut self) -> Result<(), io::Error> {
    loop {
        // === SINGLE POLL CALL ===
        let events = self.event_manager.wait_for_events(1000)?;
        
        for (token, readable, writable, error) in events {
            // Handle all events from the SINGLE poll call
        }
    }
}
```

---

### Q3: Why is it important to use only one select and how was it achieved?

**Answer:**

**Why Important:**
1. **Efficiency**: One system call monitors all sockets simultaneously
2. **Scalability**: Handles thousands of connections without thread-per-connection overhead
3. **Resource Usage**: Doesn't waste CPU/memory on idle connections
4. **Fairness**: All clients serviced in a single loop iteration

**How Achieved:**
1. **Event Manager** (`src/server/event_manager.rs`):
   - Maintains single `Poll` instance
   - All sockets registered with this instance
   - One `poll()` call returns events for all sockets

2. **Dynamic Interest Registration**:
   - Initially: Register client with `Interest::READABLE`
   - After request parsed: Reregister with `Interest::READABLE | Interest::WRITABLE`
   - After response sent: Reregister back to `Interest::READABLE`

3. **Write Buffering**:
   - Responses queued in `write_buffer` instead of blocking
   - Poll notifies when socket ready for writing
   - Gradual writes as socket becomes available

---

### Q4: Is there only one read or write per client per select (or equivalent)?

**Answer:** ✅ **YES - This is CRITICAL for proper I/O multiplexing**

**Read Operations:**
- Location: `src/server/streaming_connection.rs` - `try_read_with_limit()`
- **ONE `read()` call per invocation**:

```rust
pub fn try_read_with_limit(&mut self, max_body_size: Option<usize>) 
    -> io::Result<Option<HttpRequest>> {
    // === SINGLE READ OPERATION PER CALL ===
    let mut temp_buffer = [0u8; 8192];
    
    match self.stream.read(&mut temp_buffer) {
        Ok(n) => {
            self.buffer.extend_from_slice(&temp_buffer[..n]);
            // Try to parse accumulated data
            // If incomplete, returns Ok(None) and waits for next poll event
        }
    }
}
```

**Write Operations:**
- Location: `src/server/streaming_connection.rs` - `try_write()`
- **ONE `write()` call per invocation**:

```rust
pub fn try_write(&mut self) -> io::Result<bool> {
    // === SINGLE WRITE OPERATION PER CALL ===
    let remaining = &self.write_buffer[self.write_position..];
    
    match self.stream.write(remaining) {
        Ok(n) => {
            self.write_position += n;
            // If more data remains, returns Ok(false)
            // Poll will notify when socket writable again
        }
    }
}
```

**Why This Matters:**
- Old code: Loop with `read()` until `WouldBlock` - **multiple reads per poll event**
- New code: Single `read()`, accumulate data, wait for next poll - **one read per poll event**

---

### Q5: Are the return values for I/O functions checked properly?

**Answer:** ✅ **YES**

**Read Error Handling:**
```rust
match self.stream.read(&mut temp_buffer) {
    Ok(0) => {
        // Client closed - return ConnectionAborted error
        return Err(io::Error::new(
            io::ErrorKind::ConnectionAborted,
            "Connection closed by client",
        ));
    }
    Ok(n) => { /* Success - process n bytes */ }
    Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
        // No data available - return Ok(None)
        return Ok(None);
    }
    Err(e) => {
        // I/O error - propagate up for connection close
        return Err(e);
    }
}
```

**Write Error Handling:**
```rust
match self.stream.write(remaining) {
    Ok(0) => {
        // Socket closed
        return Err(io::Error::new(
            io::ErrorKind::WriteZero,
            "Failed to write to socket",
        ));
    }
    Ok(n) => { /* Success - advance position */ }
    Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
        // Socket not ready - return Ok(false)
        return Ok(false);
    }
    Err(e) => {
        // I/O error - propagate up
        return Err(e);
    }
}
```

---

### Q6: If an error is returned by the previous functions on a socket, is the client removed?

**Answer:** ✅ **YES**

**Error Handling in Event Loop:**
```rust
// In event_loop()
if readable {
    if let Err(e) = self.handle_client_read(token) {
        println!("Read error for client {}: {}", token.0, e);
        self.handle_connection_close(token); // ← Client removed
        continue;
    }
}

if writable {
    if let Err(e) = self.handle_client_write(token) {
        println!("Write error for client {}: {}", token.0, e);
        self.handle_connection_close(token); // ← Client removed
        continue;
    }
}
```

**Connection Cleanup:**
```rust
fn handle_connection_close(&mut self, client_token: Token) {
    if let Some(mut connection) = self.connections.remove(&client_token) {
        // Deregister from epoll/kqueue
        let _ = self.event_manager.deregister(&mut connection.stream);
        // TcpStream dropped, socket closed
    }
}
```

---

### Q7: Is writing and reading ALWAYS done through a select (or equivalent)?

**Answer:** ✅ **YES**

**Read Path:**
1. Client sends data → kernel buffers data
2. `poll()` detects socket is readable
3. Event loop calls `handle_client_read()`
4. `try_read_with_limit()` performs ONE read
5. If incomplete request → wait for next `poll()` notification

**Write Path:**
1. Response generated → queued in `write_buffer`
2. Socket reregistered with `WRITABLE` interest
3. `poll()` detects socket is writable
4. Event loop calls `handle_client_write()`
5. `try_write()` performs ONE write
6. If incomplete → wait for next `poll()` notification

**No Direct I/O:**
- ❌ No blocking `read()` loops
- ❌ No blocking `write()` loops
- ❌ No I/O outside of poll event handlers
- ✅ All I/O triggered by poll events
- ✅ All I/O non-blocking
- ✅ All I/O checked for errors

---

## Why Two Buffers?

### Read Buffer (`buffer: Vec<u8>`)
- **Direction**: Network → Application
- **Purpose**: Accumulate incoming request data
- **Problem**: HTTP request may arrive in multiple TCP packets
- **Solution**: Keep reading into buffer until complete request parsed

### Write Buffer (`write_buffer: Vec<u8>`)
- **Direction**: Application → Network
- **Purpose**: Queue outgoing response data
- **Problem**: Socket may not accept all response data in one write (buffer full, slow network)
- **Solution**: Queue response, write incrementally as socket becomes writable

### Example Scenario:
```
1. Client sends request in 3 packets
   - poll() → readable → read 512 bytes into buffer
   - poll() → readable → read 300 bytes into buffer  
   - poll() → readable → read 188 bytes into buffer
   - Now complete request parsed from buffer

2. Server generates 50KB response
   - Queue 50KB in write_buffer
   - poll() → writable → write 32KB (socket buffer full)
   - poll() → writable → write 18KB (complete)
   - Now write_buffer empty
```

**This is standard practice** in all high-performance servers (nginx, Node.js, etc.)

---

## Summary

✅ **All Audit Requirements Met:**

1. ✅ Uses `epoll`/`kqueue`/`IOCP` via `mio::Poll`
2. ✅ Single poll call per event loop iteration
3. ✅ One read operation per readable event
4. ✅ One write operation per writable event
5. ✅ All I/O is non-blocking
6. ✅ All return values checked
7. ✅ Clients removed on errors
8. ✅ All I/O through poll events only
9. ✅ Proper read/write buffer separation
10. ✅ Scalable to thousands of concurrent connections

---

## Performance Benefits

- **Old Architecture**: Multiple poll calls + blocking I/O in loops
- **New Architecture**: Single poll call + non-blocking I/O

**Result:**
- Better CPU efficiency
- Lower latency
- Higher throughput
- Proper connection management
- Industry-standard design pattern
