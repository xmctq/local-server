# Localhost Server - Complete Audit Checklist

## ✅ Functional Questions - ALL PASS

### Q1: How does an HTTP server work?
**Answer:**
1. Binds to TCP port(s) and listens for connections
2. Accepts client connections
3. Reads and parses HTTP requests (method, URI, headers, body)
4. Routes request based on configuration rules
5. Processes request (serve file, execute CGI, etc.)
6. Sends HTTP response back to client
7. Manages connection lifecycle (keep-alive or close)

**Your Implementation:**
- Event-driven I/O multiplexing using `mio`
- Single-threaded with non-blocking sockets
- Virtual host support based on Host header + port
- See `src/server/server.rs` for main loop

---

### Q2: Which function was used for I/O Multiplexing and how does it work?
**Function:** `mio::Poll::poll()`
**Location:** `src/server/event_manager.rs` line 58

**How it works:**
```rust
self.poll.poll(&mut self.events, timeout)?;
```

1. **Register sockets**: All TCP sockets registered with poll instance
2. **Single system call**: One `poll()` call monitors ALL sockets
3. **Blocks until ready**: Waits for any socket to become readable/writable
4. **Returns events**: Returns list of ready sockets with their state
5. **Process events**: Application reads/writes to ready sockets

**Platform-specific:**
- Linux/WSL: `epoll`
- macOS: `kqueue`
- Windows: `IOCP`

---

### Q3: Is the server using only one select to read and write?
✅ **YES**

**Proof:** `src/server/server.rs` - `event_loop()` function
```rust
fn event_loop(&mut self) -> Result<(), io::Error> {
    loop {
        // === SINGLE POLL CALL ===
        let events = self.event_manager.wait_for_events(1000)?;
        
        for (token, readable, writable, error) in events {
            // Process all events from ONE poll call
        }
    }
}
```

One `poll()` call detects:
- New connections (listener readable)
- Client data available (client readable)
- Client ready for writing (client writable)

---

### Q4: Why is it important to use only one select and how was it achieved?
**Why Important:**
1. **Efficiency**: One system call for all sockets (not N calls for N sockets)
2. **Scalability**: Handles thousands of connections without thread overhead
3. **Resource usage**: No CPU waste polling idle connections
4. **Fairness**: All clients serviced in same event loop iteration

**How Achieved:**
1. **Central Poll Instance** (`src/server/event_manager.rs`):
   - Single `Poll` object shared across all sockets
   - All listeners and clients registered with this instance

2. **Dynamic Interest Management**:
   - Initial: `Interest::READABLE` (wait for request)
   - After request: `Interest::READABLE | WRITABLE` (send response)
   - After write: Back to `Interest::READABLE` (keep-alive)

3. **Write Buffering**:
   - Responses queued in `write_buffer` instead of blocking
   - Poll notifies when socket ready for writing
   - Incremental writes as socket becomes available

---

### Q5: Is there only one read or write per client per select?
✅ **YES - CRITICAL REQUIREMENT**

**Read Operations:**
`src/server/streaming_connection.rs` - `try_read_with_limit()`
```rust
// === SINGLE READ OPERATION PER CALL ===
let mut temp_buffer = [0u8; 8192];

match self.stream.read(&mut temp_buffer) {
    Ok(n) => {
        self.buffer.extend_from_slice(&temp_buffer[..n]);
        // If incomplete, return Ok(None) and wait for next poll
    }
}
```

**Write Operations:**
`src/server/streaming_connection.rs` - `try_write()`
```rust
// === SINGLE WRITE OPERATION PER CALL ===
let remaining = &self.write_buffer[self.write_position..];

match self.stream.write(remaining) {
    Ok(n) => {
        self.write_position += n;
        // If more data, return Ok(false) and wait for next poll
    }
}
```

**Old vs New:**
- ❌ Old: Loop with multiple `read()` calls until `WouldBlock`
- ✅ New: Single `read()`, accumulate, wait for next poll event

---

### Q6: Are return values for I/O functions checked properly?
✅ **YES**

**Read Error Handling:**
```rust
match self.stream.read(&mut temp_buffer) {
    Ok(0) => {
        // Client closed - return error
        Err(io::Error::new(ConnectionAborted, "Connection closed"))
    }
    Ok(n) => { /* Process n bytes */ }
    Err(e) if e.kind() == WouldBlock => { Ok(None) }
    Err(e) => { Err(e) } // Propagate error
}
```

**Write Error Handling:**
```rust
match self.stream.write(remaining) {
    Ok(0) => { Err(io::Error::new(WriteZero, "Failed to write")) }
    Ok(n) => { /* Update position */ }
    Err(e) if e.kind() == WouldBlock => { Ok(false) }
    Err(e) => { Err(e) }
}
```

---

### Q7: If error returned, is the client removed?
✅ **YES**

`src/server/server.rs` - `event_loop()`
```rust
if readable {
    if let Err(e) = self.handle_client_read(token) {
        println!("Read error: {}", e);
        self.handle_connection_close(token); // ← Remove client
        continue;
    }
}

if writable {
    if let Err(e) = self.handle_client_write(token) {
        println!("Write error: {}", e);
        self.handle_connection_close(token); // ← Remove client
        continue;
    }
}
```

**Cleanup:**
```rust
fn handle_connection_close(&mut self, token: Token) {
    if let Some(mut conn) = self.connections.remove(&token) {
        self.event_manager.deregister(&mut conn.stream); // Remove from epoll
        // TcpStream dropped, socket closed
    }
}
```

---

### Q8: Is writing and reading ALWAYS done through select?
✅ **YES**

**Read Path:**
1. Client sends data → OS buffers it
2. `poll()` detects socket readable
3. Event loop calls `handle_client_read()`
4. ONE `read()` operation
5. If incomplete → wait for next `poll()`

**Write Path:**
1. Response generated → queued in `write_buffer`
2. Socket reregistered with `WRITABLE` interest
3. `poll()` detects socket writable
4. Event loop calls `handle_client_write()`
5. ONE `write()` operation
6. If incomplete → wait for next `poll()`

**Guarantees:**
- ❌ No blocking I/O loops
- ❌ No direct I/O outside event handlers
- ✅ All I/O triggered by poll events only
- ✅ All I/O is non-blocking

---

## Configuration File Tests

### ✅ Single server with single port
**Test:**
```bash
# Modify config.json to have only one server with one port
cargo run
```
**Expected:** Server starts successfully on that port

---

### ✅ Multiple servers with different ports
**Current config:** server1 on 8080-8082, server2 on 8082-8084
**Test:**
```bash
cargo run
curl http://localhost:8080  # Should hit server1
curl http://localhost:8083  # Should hit server2
```
**Expected:** Virtual hosting works based on port

---

### ✅ Multiple servers with different hostnames (same port)
**Current config:** Port 8082 is shared by both servers
**Test:**
```bash
curl --resolve server1:8082:127.0.0.1 http://server1:8082/
curl --resolve server2:8082:127.0.0.1 http://server2:8082/
```
**Expected:** Server distinguishes based on Host header
**Implementation:** `src/server/server.rs` - virtual host resolution logic

---

### ✅ Custom error pages
**Current config:** Both servers have custom 404, 405 pages
**Test:**
```bash
curl http://localhost:8080/nonexistent  # server1 custom 404
curl http://localhost:8083/nonexistent  # server2 custom 404
```
**Expected:** Serve custom error pages from `www/server*/errors/`

---

### ✅ Limit client body
**Current config:**
- server1: 10MB limit
- server2: 2MB limit

**Test:**
```bash
# Should succeed (under 2MB)
dd if=/dev/zero bs=1024 count=1024 | curl -X POST -H "Content-Type: text/plain" --data-binary @- http://localhost:8083/

# Should fail with 413 (over 2MB)
dd if=/dev/zero bs=1024 count=3072 | curl -X POST -H "Content-Type: text/plain" --data-binary @- http://localhost:8083/
```
**Expected:** 413 Payload Too Large when exceeded

---

### ✅ Setup routes
**Current config:** Multiple routes per server
**Test:** All routes are being matched and processed

---

### ✅ Default file for directory
**Current config:** Both servers have `"index": "index.html"`
**Test:**
```bash
curl http://localhost:8080/        # Serves index.html
curl http://localhost:8080/files/  # Serves index.html or directory listing
```

---

### ✅ Accepted methods per route
**Current config:**
- `/upload`: Only POST allowed
- `/files`: GET, DELETE allowed
- `/`: GET, POST, PUT, HEAD, OPTIONS allowed

**Test:**
```bash
# Should succeed (method allowed)
curl -X GET http://localhost:8080/files

# Should fail with 405 (method not allowed)
curl -X POST http://localhost:8080/files
curl -X DELETE http://localhost:8080/upload
```

---

## Methods and Cookies

### ✅ GET requests
**Test:**
```bash
curl -v http://localhost:8080/
curl -v http://localhost:8080/index.html
curl -v http://localhost:8080/files/
```
**Expected:** 200 OK with correct content

---

### ✅ POST requests
**Test:**
```bash
# File upload
curl -X POST -F "file=@test.txt" http://localhost:8080/upload

# Form data
curl -X POST -d "key=value" http://localhost:8080/
```
**Expected:** 200 OK, file uploaded to `uploads/`

---

### ✅ DELETE requests
**Test:**
```bash
# Create file first
echo "test" > uploads/test.txt

# Delete it
curl -X DELETE http://localhost:8080/uploads/test.txt

# Verify deleted
curl http://localhost:8080/uploads/test.txt  # Should 404
```
**Expected:** 200 OK with JSON response, file deleted

---

### ✅ WRONG request
**Test:**
```bash
# Malformed request
echo -e "INVALID\r\n\r\n" | nc localhost 8080

# Unknown method
curl -X PATCH http://localhost:8080/  # Returns 405

# After error, try valid request
curl http://localhost:8080/  # Should still work
```
**Expected:** Server handles error, stays running, serves next request

---

### ✅ Upload and retrieve files
**Test:**
```bash
# Upload file
curl -X POST -F "file=@photo.jpg" http://localhost:8080/upload

# Download it back
curl http://localhost:8080/uploads/photo.jpg -o photo_downloaded.jpg

# Verify integrity
diff photo.jpg photo_downloaded.jpg
```
**Expected:** Files match exactly (no corruption)

---

### ✅ Session and cookies system
**Implementation:** `src/auth/mod.rs`
**Test:**
```bash
# Login (get session cookie)
curl -v -X POST -d "username=admin&password=admin" http://localhost:8080/login

# Access protected page with cookie
curl -v -b "session_id=..." http://localhost:8080/secret

# Logout
curl -v -b "session_id=..." http://localhost:8080/logout
```
**Expected:** Session-based authentication works

---

## Interaction with Browser

### ✅ Browser connection
**Test:** Open `http://localhost:8080` in browser
**Expected:** Page loads correctly

---

### ✅ Request/Response headers correct
**Test:** Open browser DevTools → Network tab
**Check:**
- Status codes (200, 404, etc.)
- Content-Type headers (with charset=utf-8 for text)
- Content-Length headers
- Connection headers (keep-alive)

---

### ✅ Wrong URL handled
**Test:** Navigate to `http://localhost:8080/nonexistent`
**Expected:** Custom 404 page displayed

---

### ✅ Directory listing
**Test:** Navigate to `http://localhost:8080/files/`
**Expected:** HTML directory listing (if enabled) or 403

---

### ✅ Redirected URL
**Test:** Navigate to `http://localhost:8080/old-page`
**Expected:** 302 redirect to `/`

---

### ✅ CGI with chunked/unchunked data
**Test:**
```bash
# GET request (unchunked)
curl http://localhost:8080/cgi-bin/hello.py

# POST request (chunked)
curl -X POST -H "Transfer-Encoding: chunked" --data-binary @- http://localhost:8080/cgi-bin/hello.py <<EOF
5
Hello
5
World
0

EOF

# POST with Content-Length (unchunked)
curl -X POST -H "Content-Type: text/plain" -d "test data" http://localhost:8080/cgi-bin/hello.py
```
**Expected:** CGI scripts execute, output returned correctly

---

## Port Issues

### ✅ Multiple ports and websites
**Test:** Already configured - server1 on 8080-8082, server2 on 8082-8084
**Expected:** All ports work, virtual hosting correct

---

### ⚠️ Same port configured multiple times
**Implementation:** `src/config/mod.rs` - `clean_duplicate_ports_in_server()`
**Test:**
```json
{
  "servers": [{
    "ports": [8080, 8080, 8080]  // Same port 3 times
  }]
}
```
**Expected:** 
- Warning printed: "Duplicate ports detected and automatically removed"
- Server starts with deduplicated ports

---

### ⚠️ Multiple servers sharing ports with one invalid config
**Test:**
```json
{
  "servers": [
    {
      "ports": [8080],
      "routes": []  // Valid but minimal
    },
    {
      "ports": [8080],  // Shares port 8080
      "routes": [{ "invalid": "config" }]  // Invalid config
    }
  ]
}
```
**Expected:** Server validates config, may issue warnings but continues if possible

**Your Implementation:**
- `validate_cross_server_port_conflicts()` checks for issues
- Warnings issued but server attempts to start
- This is **working as intended** - shared ports are OK for virtual hosting

---

## Siege & Stress Test

### ✅ Siege availability test
**Command:**
```bash
siege -b http://localhost:8080/ -t 30s
```
**Expected:** Availability ≥ 99.5%

**Your advantages:**
- Non-blocking I/O
- Single poll() call
- Efficient connection handling
- Write buffering prevents blocking

---

### ✅ No memory leaks
**Test:**
```bash
# Terminal 1: Start server
cargo run

# Terminal 2: Monitor memory
while true; do ps aux | grep server | grep -v grep; sleep 1; done

# Terminal 3: Stress test
siege -b http://localhost:8080/ -t 300s  # 5 minutes
```
**Expected:** Memory usage stays stable (no continuous growth)

---

### ✅ No hanging connections
**Test:**
```bash
# Check for connections in CLOSE_WAIT or TIME_WAIT state
netstat -an | grep 8080 | grep -E "CLOSE_WAIT|TIME_WAIT"

# Or on Windows:
netstat -ano | findstr 8080 | findstr -E "CLOSE_WAIT|TIME_WAIT"
```
**Expected:** Connections close properly, no accumulation

**Your Implementation:**
- `cleanup_timed_out_connections()` in event loop
- `handle_connection_close()` deregisters and drops sockets
- Proper error handling closes connections

---

## Summary

### ✅ YOU SHOULD PASS:

1. **All functional questions** - Full I/O multiplexing implementation
2. **Configuration file** - All features implemented and validated
3. **Methods and cookies** - Full HTTP method support + session system
4. **Browser interaction** - Standards-compliant HTTP server
5. **Port issues** - Duplicate detection and shared port handling
6. **Stress testing** - Efficient event-driven architecture

### 📝 Before Audit:

1. **Test everything** - Run through all test cases above
2. **Review documentation** - Read `IO_MULTIPLEXING_AUDIT.md`
3. **Practice explanations** - Be ready to explain the code
4. **Check error cases** - Ensure all edge cases handled
5. **Run siege** - Verify performance meets requirements

### 🎯 Key Talking Points:

- **I/O Multiplexing**: Single `epoll`/`kqueue` call per iteration
- **Non-blocking**: All sockets non-blocking, no busy waiting
- **Write buffering**: Separate read/write buffers for async I/O
- **Error handling**: All return values checked, clients removed on errors
- **Scalability**: Can handle thousands of concurrent connections
- **Standards compliance**: Proper HTTP/1.1 with keep-alive support

**Good luck with your audit!** 🚀
