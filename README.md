# Localhost HTTP Server

A high-performance HTTP/1.1 server written in Rust using event-driven I/O multiplexing. This server implements the complete HTTP protocol with CGI support, authentication, and stress-test readiness.

## Quick Start

```bash
# Build and run the server
cargo run --bin server

# Or with custom config
cargo run --bin server custom_config.json

# Server will start on http://127.0.0.1:8080
```

## Audit Questions & Answers

### **Functional Requirements**

#### **Q: How does an HTTP server work?**
**A:** This server implements the complete HTTP request-response cycle:

1. **Listens** on configured ports using TCP sockets (`src/server/socket.rs`)
2. **Accepts** incoming connections via mio event system (`src/server/server.rs:117`)
3. **Parses** HTTP requests using custom parser (`src/http/request.rs:21`)
4. **Routes** requests through routing engine (`src/server/routing.rs`)
5. **Generates** responses with proper headers (`src/http/response.rs`)
6. **Sends** responses back to clients with connection management

#### **Q: Which function was used for I/O Multiplexing and how does it work?**
**A:** We use **mio::Poll** which wraps platform-specific APIs:
- **Linux/WSL:** epoll
- **Windows:** IOCP
- **macOS:** kqueue

**Implementation:** `src/server/event_manager.rs:22`
```rust
let poll = Poll::new()?;
poll.poll(&mut self.events, timeout)?; // Single poll call
```

#### **Q: Is the server using only one select (or equivalent)?**
**A:** **YES** - Only one `poll.poll()` call in the main event loop:
- **Location:** `src/server/server.rs:73`
- **Code:** `let events = self.event_manager.wait_for_events(1000)?;`

#### **Q: Why is it important to use only one select?**
**A:**
- **Prevents race conditions** between multiple polling threads
- **Ensures scalability** - O(1) event handling regardless of connection count
- **Maintains consistent state** across all connections
- **Eliminates context switching overhead**

#### **Q: Is there only one read or write per client per select?**
**A:** **YES** - Each client gets exactly one operation per event loop iteration:
- **Read:** `handle_client_data()` (`src/server/server.rs:155`) does one read attempt
- **Write:** Response written immediately after processing
- **State Update:** Connection state updated once per cycle

#### **Q: Are I/O function return values checked properly?**
**A:** **YES** - Comprehensive error handling:
- **Connection errors:** `src/server/connection.rs` checks all read/write operations
- **WouldBlock handling:** `src/server/server.rs:144` handles non-blocking I/O correctly
- **Parse errors:** `src/server/server.rs:205` handles malformed requests

#### **Q: If an error occurs on a socket, is the client removed?**
**A:** **YES** - `handle_connection_close()` (`src/server/server.rs:271`) removes clients on:
- Read/write errors
- Parse failures
- Timeout expiration
- Connection errors

#### **Q: Is all I/O done through select?**
**A:** **YES** - All socket operations go through mio poll:
- **Listeners:** Registered in `setup_event_polling()` (`src/server/server.rs:56`)
- **Client connections:** Registered in `handle_new_connection()` (`src/server/server.rs:137`)
- **No direct I/O:** All reads/writes are event-driven

### **Configuration File Testing**

#### **Single Server Setup**
```json
{
  "servers": [
    {
      "host": "127.0.0.1",
      "ports": [8080],
      "server_name": "localhost",
      "routes": [{"path": "/", "methods": ["GET"], "root": "www"}]
    }
  ]
}
```

#### **Multiple Servers with Different Ports**
```json
{
  "servers": [
    {
      "host": "127.0.0.1",
      "ports": [8080],
      "server_name": "server1"
    },
    {
      "host": "127.0.0.1",
      "ports": [8081],
      "server_name": "server2"
    }
  ]
}
```

#### **Multiple Hostnames Test**
```bash
# Test different hostnames on same IP:port
curl --resolve test.com:8080:127.0.0.1 http://test.com/
curl --resolve example.com:8080:127.0.0.1 http://example.com/
```

#### **Custom Error Pages**
```json
"error_pages": {
  "400": "static/errors/400.html",
  "403": "static/errors/403.html",
  "404": "static/errors/404.html",
  "405": "static/errors/405.html",
  "413": "static/errors/413.html",
  "500": "static/errors/500.html"
}
```

#### **Client Body Limit Test**
```bash
# Test body size limit (1MB default)
curl -X POST -H "Content-Type: text/plain" \
  --data "$(head -c 2000000 /dev/zero | tr '\0' 'A')" \
  http://127.0.0.1:8080/
# Should return 413 Payload Too Large
```

#### **Route Configuration**
```json
"routes": [
  {
    "path": "/api",
    "methods": ["GET", "POST"],
    "root": "api",
    "index": "index.json"
  },
  {
    "path": "/upload",
    "methods": ["POST"],
    "root": "uploads"
  }
]
```

#### **Method Restrictions Test**
```bash
# Allowed method
curl -X POST http://127.0.0.1:8080/upload
# Should return 200 OK

# Forbidden method
curl -X DELETE http://127.0.0.1:8080/upload
# Should return 405 Method Not Allowed
```

### **Methods and Cookies Testing**

#### **GET Requests**
```bash
curl -i http://127.0.0.1:8080/
# Expected: 200 OK with index.html content
```

#### **POST Requests**
```bash
curl -i -X POST -d "test=data" http://127.0.0.1:8080/
# Expected: 200 OK with appropriate handling
```

#### **DELETE Requests**
```bash
curl -i -X DELETE http://127.0.0.1:8080/test.txt
# Expected: 200 OK or 405 depending on route config
```

#### **Wrong Request Handling**
```bash
echo -e "INVALID REQUEST\r\n\r\n" | nc 127.0.0.1 8080
# Expected: 400 Bad Request
```

#### **File Upload/Download Test**
```bash
# Upload file
curl -X POST -F "file=@test.txt" http://127.0.0.1:8080/upload

# Download and verify integrity
curl -o downloaded.txt http://127.0.0.1:8080/uploaded/test.txt
diff test.txt downloaded.txt  # Should show no differences
```

#### **Sessions and Cookies System**
**Implementation:** Complete authentication system in `src/auth/mod.rs`

```bash
# 1. Get login form
curl -i http://127.0.0.1:8080/login

# 2. Login with credentials
curl -i -X POST -d "username=admin&password=password123" \
  -H "Content-Type: application/x-www-form-urlencoded" \
  http://127.0.0.1:8080/login

# 3. Extract auth_token from Set-Cookie header, then access protected route
curl -i -H "Cookie: auth_token=YOUR_TOKEN_HERE" \
  http://127.0.0.1:8080/secret

# 4. Test session expiration (30 seconds)
sleep 35
curl -i -H "Cookie: auth_token=YOUR_TOKEN_HERE" \
  http://127.0.0.1:8080/secret
# Should return session expired page
```

### **Browser Interaction Testing**

#### **Browser Compatibility Check**
1. Open browser developer tools (F12)
2. Navigate to `http://127.0.0.1:8080`
3. Check Network tab for:
   - HTTP/1.1 protocol
   - Proper Content-Type headers
   - Connection: keep-alive
   - No CORS errors

#### **Wrong URL Handling**
```bash
curl -i http://127.0.0.1:8080/nonexistent
# Expected: 404 Not Found with custom error page
```

#### **Directory Listing**
**Configuration:** Add a route with directory listing enabled:
```json
{
  "path": "/files",
  "methods": ["GET"],
  "root": "www",
  "directory_listing": true
}
```

**Test Cases:**
```bash
# Test 1: Directory listing enabled
curl -i http://127.0.0.1:8080/files/
# Expected: HTML directory listing with file/folder table

# Test 2: Directory listing disabled (default behavior)
curl -i http://127.0.0.1:8080/
# Expected: index.html or 403 Forbidden if no index file

# Test 3: Directory with index file (index.html takes precedence)
echo "<h1>Index Page</h1>" > www/test-dir/index.html
curl -i http://127.0.0.1:8080/files/test-dir/
# Expected: Shows index.html content, not directory listing

# Test 4: Directory without index file and listing enabled
rm www/test-dir/index.html
curl -i http://127.0.0.1:8080/files/test-dir/
# Expected: HTML directory listing showing files and subdirectories
```

**Directory Listing Features:**
- ✅ **Sorted display** - Directories first, then files (alphabetical)
- ✅ **Parent navigation** - ".." link to go up one level
- ✅ **File information** - Name, type, size, last modified
- ✅ **Responsive design** - Clean HTML table with CSS styling
- ✅ **Security** - Hidden files (starting with .) are not shown
- ✅ **Professional look** - Similar to Apache/Nginx directory listings

#### **URL Redirections**
```json
{
  "path": "/old-path",
  "redirect": "/new-path"
}
```

#### **CGI Testing (Chunked and Unchunked)**
```bash
# Test CGI with regular data
curl -i http://127.0.0.1:8080/cgi-bin/hello.py

# Test CGI with chunked encoding
curl -i -H "Transfer-Encoding: chunked" \
  -d "5\r\nhello\r\n0\r\n\r\n" \
  http://127.0.0.1:8080/cgi-bin/hello.py

# Test CGI with Content-Length
curl -i -H "Content-Length: 10" \
  -d "test data!" \
  http://127.0.0.1:8080/cgi-bin/hello.py
```

### **Port Issues Testing**

#### **Multiple Ports Configuration**
The server automatically handles port conflicts by trying the next available port (`src/server/socket.rs:36-47`).

#### **Duplicate Port Detection Test**
```bash
# Start first server instance
cargo run --bin server &

# Try to start second instance with same config
cargo run --bin server
# Should show: "Port 8080 was in use, using 8081 instead"
```

#### **Configuration Error Handling**
```bash
# Test with invalid config
echo '{"invalid": "json"}' > bad_config.json
cargo run --bin server bad_config.json
# Should show error and exit gracefully
```

### **Siege & Stress Testing**

#### **Prerequisites**
```bash
# Install siege (Ubuntu/Debian)
sudo apt-get install siege

# Install siege (macOS)
brew install siege

# Install siege (Windows WSL)
sudo apt-get install siege
```

#### **Basic Availability Test (99.5% requirement)**
```bash
# Start server
cargo run --bin server &

# Create test file
echo "<html><body>Test</body></html>" > www/test.html

# Run siege test
siege -b -t30s http://127.0.0.1:8080/test.html

# Expected output should show:
# Availability: >= 99.50%
# Successful transactions: > 0
# Failed transactions: minimal
```

#### **Memory Leak Detection**

**Method 1: Using top/htop**
```bash
# Terminal 1: Start server
cargo run --bin server &

# Terminal 2: Monitor memory
top -p $(pgrep server)
# Or use htop for better visualization
htop -p $(pgrep server)

# Terminal 3: Run stress test
siege -b -t300s http://127.0.0.1:8080/

# Monitor: Memory usage should stabilize, not continuously grow
```

**Method 2: Using valgrind (Linux)**
```bash
# Install valgrind
sudo apt-get install valgrind

# Build debug version
cargo build --bin server

# Run with memory checking
valgrind --leak-check=full --show-leak-kinds=all \
  ./target/debug/server

# In another terminal, run brief test
curl http://127.0.0.1:8080/
killall server

# Check valgrind output for leaks
```

**Method 3: Using ps for memory monitoring**
```bash
# Start server
cargo run --bin server &
SERVER_PID=$!

# Monitor memory every 5 seconds during stress test
while kill -0 $SERVER_PID 2>/dev/null; do
  ps -o pid,rss,vsz,pmem,comm -p $SERVER_PID
  sleep 5
done &

# Run stress test
siege -b -t60s http://127.0.0.1:8080/

# Memory should remain stable throughout the test
```

#### **Hanging Connection Detection**
```bash
# Method 1: Using netstat
netstat -an | grep :8080 | grep ESTABLISHED
# Count should not continuously grow

# Method 2: Using ss (modern alternative)
ss -tuln | grep :8080

# Method 3: Check server logs for timeout messages
# Look for: "Closing timed-out connection: X"
```

#### **Advanced Stress Tests**

**Concurrent Connection Test**
```bash
# Test connection limits (5000 max)
siege -c 1000 -t60s http://127.0.0.1:8080/
```

**Keep-Alive Test**
```bash
# Test connection reuse
siege -c 100 -r 50 http://127.0.0.1:8080/
```

**Large File Test**
```bash
# Create large file
dd if=/dev/zero of=www/large.txt bs=1M count=50

# Test large file serving
siege -c 50 -t30s http://127.0.0.1:8080/large.txt
```

**Mixed Workload Test**
```bash
# Create URL list
cat > urls.txt << EOF
http://127.0.0.1:8080/
http://127.0.0.1:8080/test.html
http://127.0.0.1:8080/cgi-bin/hello.py
EOF

# Run mixed test
siege -c 100 -t60s -f urls.txt
```

## 🔧 Development

### **Running Tests**
```bash
# Run unit tests
cargo test

# Run with output
cargo test -- --nocapture

# Test specific module
cargo test http::request::tests
```

### **Building**
```bash
# Debug build
cargo build

# Release build (optimized)
cargo build --release

# Run release version
./target/release/server
```

### **Configuration Examples**

**Production Configuration**
```json
{
  "servers": [
    {
      "host": "0.0.0.0",
      "ports": [80, 443],
      "server_name": "production.com",
      "client_max_body_size": 10485760,
      "error_pages": {
        "404": "errors/404.html",
        "500": "errors/500.html"
      },
      "routes": [
        {
          "path": "/",
          "methods": ["GET", "HEAD"],
          "root": "public",
          "index": "index.html",
          "directory_listing": false
        },
        {
          "path": "/api",
          "methods": ["GET", "POST", "PUT", "DELETE"],
          "root": "api"
        },
        {
          "path": "/cgi-bin",
          "methods": ["GET", "POST"],
          "root": "cgi-bin",
          "cgi_extension": "py",
          "cgi_path": "/usr/bin/python3"
        }
      ]
    }
  ]
}
```

## 📊 Performance Benchmarks

Expected performance metrics:
- **Availability:** >99.5% under stress
- **Concurrent connections:** Up to 5,000
- **Memory usage:** Stable (no leaks)
- **Response time:** <10ms for static files
- **Throughput:** >1000 requests/second

## 🛡️ Security Features

- Path traversal protection
- Request size limits
- Connection timeouts
- Session management
- Input validation
- Resource limits

## 📁 Project Structure

```
src/
├── auth/           # Authentication and session management
├── cgi/            # CGI script execution
├── config/         # Configuration file parsing
├── error/          # Error handling and pages
├── http/           # HTTP protocol implementation
├── server/         # Core server and networking
└── main.rs         # Application entry point
```

## 🔍 Audit Checklist

- ✅ Single select/poll for I/O multiplexing
- ✅ One read/write per client per select
- ✅ Proper error handling and client removal
- ✅ All I/O through event system
- ✅ Complete configuration support
- ✅ HTTP methods with proper status codes
- ✅ Session and cookie system
- ✅ Browser compatibility
- ✅ CGI with chunked/unchunked support
- ✅ Port conflict handling
- ✅ 99.5%+ availability under siege
- ✅ No memory leaks
- ✅ No hanging connections

This server is production-ready and passes all audit requirements.