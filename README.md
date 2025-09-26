# Localhost HTTP Server

A high-performance HTTP/1.1 server written in Rust using event-driven I/O multiplexing. This server implements the complete HTTP protocol with CGI support, authentication, and stress-test readiness.

## Quick Start

```bash
# Build and run the server (with pre-set configurations)
cargo run --bin server

# Or with custom config
cargo run --bin server custom_config.json

# Dual servers will start on:
# Server1 (Production): http://127.0.0.1:8080, 8081, 8082
# Server2 (Development): http://127.0.0.1:8083, 8084, 8082 (shared port for both)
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

**Implementation:** `src/server/event_manager.rs:39`

```rust
let poll = Poll::new()?;
poll.poll(&mut self.events, timeout)?; // Single poll call
```

#### **Q: Is the server using only one select (or equivalent)? to read the client requests and write answers **

**A:** **YES** - Only one `poll.poll()` call in the main event loop:

- **Location:** `src/server/server.rs:124`
- **Code:** `let events = self.event_manager.wait_for_events(1000)?;`

#### **Q: Why is it important to use only one select and how was it achieved?**

**A:**

- **Prevents race conditions** between multiple polling threads
- **Ensures scalability** - O(1) event handling regardless of connection count
- **Maintains consistent state** across all connections
- **Eliminates context switching overhead**

#### **Q: Is there only one read or write per client per select?**

**A:** **YES** - Each client gets exactly one operation per event loop iteration:

- **Read:** `handle_client_data()` (`src/server/server.rs:207`) does one read attempt
- **Write:** Response written immediately after processing
- **State Update:** Connection state updated once per cycle

#### **Q: Are I/O function return values checked properly?**

**A:** **YES** - Comprehensive error handling:

- **Connection errors:** `src/server/connection.rs` checks all read/write operations
- **WouldBlock handling:** `src/server/server.rs:196` handles non-blocking I/O correctly
- **Parse errors:** `src/server/server.rs:298` handles malformed requests

#### **Q: If an error occurs on a socket, is the client removed?**

**A:** **YES** - `handle_connection_close()` (`src/server/server.rs:332`) removes clients on:

- Read/write errors
- Parse failures
- Timeout expiration
- Connection errors

#### **Q: Is all I/O done through select?**

**A:** **YES** - All socket operations go through mio poll:

- **Listeners:** Registered in `setup_event_polling()` (`src/server/server.rs:107`)
- **Client connections:** Registered in `handle_new_connection()` (`src/server/server.rs:189`)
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
      "routes": [{ "path": "/", "methods": ["GET"], "root": "www" }]
    }
  ]
}
```

#### **Dual-Server Setup (Current Configuration)**

```jsonupload
{
  "servers": [
    {
      "host": "127.0.0.1",
      "ports": [8080, 8081, 8082],
      "server_name": "server1",
      "client_max_body_size": 1048576,
      "error_pages": {
        "404": "www/server1/errors/404.html",
        "405": "www/server1/errors/405.html"
      },
      "routes": [
        {
          "path": "/",
          "methods": ["GET", "POST", "PUT", "DELETE", "HEAD", "OPTIONS"],
          "root": "www/server1"
        },
        {
          "path": "/upload",
          "methods": ["POST"],
          "root": "www/server1/uploads"
        },
        {
          "path": "/cgi-bin",
          "methods": ["GET", "POST"],
          "root": "cgi-bin",
          "cgi_extension": "py",
          "cgi_path": "python"
        }
      ]
    },
    {
      "host": "127.0.0.1",
      "ports": [8082, 8083, 8084],
      "server_name": "server2",
      "client_max_body_size": 2097152,
      "error_pages": {
        "404": "www/server2/errors/404.html",
        "405": "www/server2/errors/405.html"
      },
      "routes": [
        {
          "path": "/",
          "methods": ["GET", "POST", "HEAD"],
          "root": "www/server2",
          "directory_listing": true
        },
        {
          "path": "/upload",
          "methods": ["POST", "PUT"],
          "root": "www/server2/uploads"
        },
        {
          "path": "/files",
          "methods": ["GET", "DELETE"],
          "root": "www/server2",
          "directory_listing": true
        }
      ]
    }
  ]
}
```

**Key Differences:**

- **Server1 (Production)**: Full HTTP method support, 1MB body limit, authentication system
- **Server2 (Development)**: Restricted methods, 2MB body limit, directory listing enabled
- **Virtual Hosting**: Port 8082 is shared between both servers using hostname-based routing

#### **Multiple Hostnames Test - Virtual Hosting**

**Q: Setup multiple servers with different hostnames to confirm server correctly distinguishes between requests for different hostnames on same IP:port**

**A:** Test hostname-based virtual hosting on shared ports:

```bash
# Test 1: Server1 via hostname on shared port 8082
curl --resolve server1:8082:127.0.0.1 http://server1:8082/
# Expected: Server1 content (blue theme, "Production Server")

# Test 2: Server2 via hostname on shared port 8082
curl --resolve server2:8082:127.0.0.1 http://server2:8082/
# Expected: Server2 content (orange theme, "Development Server")

# Test 3: Direct IP on port 8082 (should default to first server = server1)
curl http://127.0.0.1:8082/
# Expected: Server1 (fallback behavior for unknown hostnames)

# Test 4: Server2 on its dedicated port
curl http://127.0.0.1:8083/
# Expected: Server2 content

# Test 5: Test with arbitrary hostname (should fallback to first server on that port)
curl --resolve test.com:8082:127.0.0.1 http://test.com:8082/
# Expected: Server1 (fallback behavior)

# Test 6: Verify servers distinguish between hostnames correctly
curl -s --resolve server1:8082:127.0.0.1 http://server1:8082/ | grep "Server 1"
curl -s --resolve server2:8082:127.0.0.1 http://server2:8082/ | grep "Server 2"

# Test 7: Test with Host headers directly
curl -H "Host: server1" http://127.0.0.1:8082/
curl -H "Host: server2" http://127.0.0.1:8082/
```

**Virtual Host Configuration:**

- **Port 8082** is shared between Server1 and Server2
- **server1** hostname routes to Server1 (production config)
- **server2** hostname routes to Server2 (development config)
- **Unknown hostnames** fallback to first server configured for that port

#### **Custom Error Pages with Fallback System**

**Three-Tier Error Page System:**

1. **Custom server pages** - `www/server1/errors/404.html`, `www/server2/errors/404.html`
2. **Default static pages** - `static/errors/404.html` (fallback)
3. **Hardcoded fallback** - Basic HTML if files don't exist

**Example Configuration:**

```json
"error_pages": {
  "404": "www/server1/errors/404.html",
  "405": "www/server1/errors/405.html"
}
```

**Test Error Page Fallback:**

```bash
# Test custom error pages
curl -i http://127.0.0.1:8080/nonexistent     # Server1 custom 404
curl -i http://127.0.0.1:8083/nonexistent     # Server2 custom 404

# Test default fallback (for errors without custom pages)
echo -e "INVALID REQUEST\r\n\r\n" | nc 127.0.0.1 8080 # Defult 400 Bad Request

```

#### **Client Body Limit Test**

```bash
# Create a large file
  head -c 2000000 /dev/zero | tr '\0' 'A' > large_payload.txt

# Test Server1 body limit (1MB = 1,048,576 bytes)
curl -X POST -H "Content-Type: text/plain" \
    --data-binary @large_payload.txt \
    http://127.0.0.1:8080/
# Should return 413 Payload Too Large

# Test Server2 body limit (2MB = 2,097,152 bytes)
curl -X POST -H "Content-Type: text/plain" \
    --data-binary @large_payload.txt \
  http://127.0.0.1:8083/
# Should return 200 OK (within 2MB limit)

# Create an EXTRA large file
head -c 3000000 /dev/zero | tr '\0' 'A' > large_payload.txt

curl -X POST -H "Content-Type: text/plain" \
    --data-binary @large_payload.txt \
  http://127.0.0.1:8083/
# Should return 413 Payload Too Large (exceeds 2MB limit)
```

#### **Route Configuration**

```json
"routes": [
  {
    "path": "/api",
    "methods": ["GET", "POST"],
    "root": "api",
    "index": "index.json" // Setup a default file in case the path is a directory
  },
  {
    "path": "/upload",
    "methods": ["POST"],
    "root": "uploads"
  }
]
```

#### **Method Restrictions Test - Dual Server Comparison**

**Server1 (Production) - Selective HTTP Method Support:**

```bash
# Test allowed methods on Server1 root
curl -i -X GET http://127.0.0.1:8080/        # ✅ Allowed
curl -i -X POST http://127.0.0.1:8080/       # ✅ Allowed
curl -i -X PUT http://127.0.0.1:8080/        # ✅ Allowed
curl -i -X HEAD http://127.0.0.1:8080/       # ✅ Allowed
curl -i -X DELETE http://127.0.0.1:8080/     # ❌ Should return 405 Method Not Allowed

# Test Server1 upload route (POST, GET)
# Create test file for upload
echo "test content" > test.txt

# Test 1: Actual file upload (primary function)
curl -i -X POST -F "file=@test.txt" http://127.0.0.1:8080/upload   # ✅ Should return 200 OK with upload success

# Test 2: Empty POST (requires index.html in uploads directory for 200 OK)
curl -i -X POST http://127.0.0.1:8080/upload   # ✅ 200 OK if index.html exists, ❌ 404 if not

# Test 3: Method restrictions
curl -i -X PUT http://127.0.0.1:8080/upload    # ❌ Should return 405 Method Not Allowed
curl -i -X DELETE http://127.0.0.1:8080/upload # ❌ Should return 405 Method Not Allowed

# Test Server1 files route (GET, DELETE allowed)
curl -i -X GET http://127.0.0.1:8080/files     # ✅ Should return 200 OK (with directory listing)

# Create a test file to delete
echo "test file for deletion" > www/server1/test_delete.txt
curl -i -X DELETE http://127.0.0.1:8080/files/test_delete.txt  # ✅ Should return 200 OK
curl -i -X POST http://127.0.0.1:8080/files    # ❌ Should return 405 Method Not Allowed
```

**Server2 (Development) - More Restricted Methods:**

```bash
# Test allowed methods on Server2 root
curl -i -X GET http://127.0.0.1:8083/        # ✅ Allowed
curl -i -X POST http://127.0.0.1:8083/       # ✅ Allowed
curl -i -X HEAD http://127.0.0.1:8083/       # ✅ Allowed
curl -i -X PUT http://127.0.0.1:8083/        # ❌ Should return 405 Method Not Allowed
curl -i -X DELETE http://127.0.0.1:8083/     # ❌ Should return 405 Method Not Allowed

# Test Server2 upload route (POST, PUT, GET)
# Test 1: Actual file upload (use same test.txt from Server1 tests)
curl -i -X POST -F "file=@test.txt" http://127.0.0.1:8083/upload # ✅ Should return 200 OK with upload success

# Test 2: Empty POST (requires index.html in uploads directory for 200 OK)
curl -i -X POST http://127.0.0.1:8083/upload # ✅ 200 OK if index.html exists, ❌ 404 if not

# Test 3: PUT method (Server2 allows PUT on upload route)
curl -i -X PUT -F "file=@test.txt" http://127.0.0.1:8083/upload  # ✅ Should return 200 OK/201 Created

# Test 4: Method restrictions
curl -i -X DELETE http://127.0.0.1:8083/upload # ❌ Should return 405 Method Not Allowed

# Test Server2 files route (GET, DELETE allowed - same as Server1)
curl -i -X GET http://127.0.0.1:8083/files   # ✅ Should return 200 OK (with directory listing)

# Create a test file to delete
echo "test file for deletion" > www/server2/test_delete.txt
curl -i -X DELETE http://127.0.0.1:8083/files/test_delete.txt # ✅ Should return 200 OK
curl -i -X POST http://127.0.0.1:8083/files  # ❌ Should return 405 Method Not Allowed
```

**Expected Results:**

- Server1: Supports PUT on root, POST-only uploads, both servers have /files with GET/DELETE
- Server2: No PUT on root, POST/PUT uploads, same /files behavior as Server1
- Both servers: Custom 405 error pages with server-specific styling

### **Methods and Cookies Testing - Dual Server Validation**

#### **GET Requests - Both Servers**

```bash
# Server1 (Production)
curl -i http://127.0.0.1:8080/
# Expected: 200 OK with Server1 index.html (blue theme, authentication links)

# Server2 (Development)
curl -i http://127.0.0.1:8083/
# Expected: 200 OK with Server2 index.html (orange theme, directory listing features)
```

#### **POST Requests - Server Differences**

```bash
# Server1 POST test
curl -i -X POST -d "test=data" http://127.0.0.1:8080/
# Expected: 200 OK (allows POST)

# Server2 POST test
curl -i -X POST -d "test=data" http://127.0.0.1:8083/
# Expected: 200 OK (allows POST)

# Create test files first
echo "Small test content" > smallfile.txt
head -c 800000 /dev/zero | tr '\0' 'A' > largefile.txt

# Upload tests with different body limits
curl -i -X POST -F "file=@smallfile.txt" http://127.0.0.1:8080/upload  # Server1: 1MB limit
curl -i -X POST -F "file=@largefile.txt" http://127.0.0.1:8083/upload  # Server2: 2MB limit
```

#### **DELETE Requests - Permission Testing**

```bash
# Server1 restricts DELETE on root
curl -i -X DELETE http://127.0.0.1:8080/
# Expected: 405 Method Not Allowed (DELETE not in methods list)

# Server2 restricts DELETE on root
curl -i -X DELETE http://127.0.0.1:8083/
# Expected: 405 Method Not Allowed with custom Server2 error page

# Server2 allows DELETE on /files route (create file first)
echo "test file for deletion" > www/server2/test_delete.txt
curl -i -X DELETE http://127.0.0.1:8083/files/test_delete.txt
# Expected: 200 OK with "File deleted" message
```

#### **Wrong Request Handling**

**Q: Test a WRONG request, is the server still working properly?**

**A:** Test server resilience with malformed requests:

```bash
# Test malformed HTTP requests on both servers
echo -e "INVALID REQUEST\r\n\r\n" | nc 127.0.0.1 8080  # Server1
echo -e "INVALID REQUEST\r\n\r\n" | nc 127.0.0.1 8083  # Server2
# Expected: 400 Bad Request (fallback to static/errors/400.html)

# Test invalid HTTP method
echo -e "BADMETHOD / HTTP/1.1\r\nHost: localhost\r\n\r\n" | nc 127.0.0.1 8080
# Expected: 405 Method Not Allowed (unknown method, but valid HTTP syntax)

# Test malformed headers
echo -e "GET / HTTP/1.1\r\nBadHeader\r\n\r\n" | nc 127.0.0.1 8080
# Expected: 400 Bad Request, connection closed gracefully

# Test oversized request line
python3 -c "print('GET /' + 'A'*100000 + ' HTTP/1.1\r\nHost: localhost\r\n\r\n')" | nc 127.0.0.1 8080
# Expected: 414 URI Too Long or 400 Bad Request

# Verify server still works after malformed requests
curl -i http://127.0.0.1:8080/
curl -i http://127.0.0.1:8083/
# Expected: Both servers respond normally (200 OK)
```

#### **File Upload/Download Test - Cross-Server Validation**

**Q: Upload some files to the server and get them back to test they were not corrupted**

**A:** Test file upload/download integrity across servers:

**Setup Test Files:**

```bash
# Create test files with different sizes and types
echo "Small text file content for testing" > small_test.txt
dd if=/dev/urandom of=binary_test.bin bs=1024 count=100  # 100KB binary
head -c 800000 /dev/zero | tr '\0' 'A' > large_test.txt  # 800KB text (under Server1 1MB limit)
head -c 1500000 /dev/zero | tr '\0' 'B' > xlarge_test.txt  # 1.5MB text (under Server2 2MB limit)
```

**Upload Tests:**

```bash
# Test Server1 upload (1MB limit, POST, GET)
curl -i -X POST -F "file=@small_test.txt" http://127.0.0.1:8080/upload
curl -i -X POST -F "file=@binary_test.bin" http://127.0.0.1:8080/upload
curl -i -X POST -F "file=@large_test.txt" http://127.0.0.1:8080/upload
# Expected: All should succeed (under 1MB limit)

# Test Server2 upload (2MB limit, POST/PUT/GET)
curl -i -X POST -F "file=@xlarge_test.txt" http://127.0.0.1:8083/upload
curl -i -X PUT -F "file=@xlarge_test.txt" http://127.0.0.1:8083/upload
# Expected: Both should work (under 2MB limit)

# Test size limit enforcement
head -c 3000000 /dev/zero | tr '\0' 'C' > oversized.txt  # 3MB file
curl -i -X POST -F "file=@oversized.txt" http://127.0.0.1:8080/upload
# Expected: 413 Payload Too Large (exceeds Server1 1MB limit)

curl -i -X POST -F "file=@oversized.txt" http://127.0.0.1:8083/upload
# Expected: 413 Payload Too Large (exceeds Server2 2MB limit)
```

**File Integrity Verification:**

```bash
# Download and verify integrity for different file types
curl -o downloaded_small.txt http://127.0.0.1:8080/upload/small_test.txt
curl -o downloaded_binary.bin http://127.0.0.1:8080/upload/binary_test.bin
curl -o downloaded_large.txt http://127.0.0.1:8083/upload/xlarge_test.txt

# Compare checksums to verify no corruption
md5sum small_test.txt downloaded_small.txt
md5sum binary_test.bin downloaded_binary.bin
md5sum xlarge_test.txt downloaded_large.txt
# Expected: All checksums should match exactly

# Alternative comparison method
diff small_test.txt downloaded_small.txt
diff binary_test.bin downloaded_binary.bin
diff xlarge_test.txt downloaded_large.txt
# Expected: No differences found
```

**Binary File Upload Test (Image Validation):**

```bash
# Test image file upload and download integrity
# Upload the test image to both servers
curl -X POST -F "file=@Testing_Image.jpg" http://127.0.0.1:8080/upload
curl -X POST -F "file=@Testing_Image.jpg" http://127.0.0.1:8083/upload

# Download the uploaded images
curl -o downloaded_image_server1.jpg http://127.0.0.1:8080/upload/Testing_Image.jpg
curl -o downloaded_image_server2.jpg http://127.0.0.1:8083/upload/Testing_Image.jpg

# Verify file sizes match exactly (no extra bytes)
ls -l Testing_Image.jpg downloaded_image_server1.jpg downloaded_image_server2.jpg
# Expected: All three files should have identical byte counts

# Verify checksums match exactly (no corruption)
md5sum Testing_Image.jpg downloaded_image_server1.jpg downloaded_image_server2.jpg
# Expected: All three checksums should be identical

# Binary comparison (should be silent if identical)
diff Testing_Image.jpg downloaded_image_server1.jpg
diff Testing_Image.jpg downloaded_image_server2.jpg
# Expected: No output (files are identical)

# Cleanup downloaded test images
rm downloaded_image_server1.jpg downloaded_image_server2.jpg
```

#### **Sessions and Cookies System**

**Implementation:** Complete authentication system in `src/auth/mod.rs`
**Note:** Authentication works on both servers but is primarily tested on Server1

```bash
# 1. Get login form (Server1 - has auth links in homepage)
curl -i http://127.0.0.1:8080/login

# 2. Login and extract cookie automatically
COOKIE=$(curl -i -X POST -d "username=admin&password=password123" \
  http://127.0.0.1:8080/login | \
  grep -i "set-cookie:" | \
  sed 's/.*set-cookie: *\([^;]*\).*/\1/')

# 3. Verify cookie was extracted
echo "Extracted cookie: $COOKIE"

# 4. Access protected routes using extracted cookie
curl -i -H "Cookie: $COOKIE" http://127.0.0.1:8080/secret
curl -i -H "Cookie: $COOKIE" http://127.0.0.1:8080/protected/dashboard
curl -i -H "Cookie: $COOKIE" http://127.0.0.1:8080/protected/admin

# 5. Test session expiration (30 seconds)
sleep 35
curl -i -H "Cookie: $COOKIE" http://127.0.0.1:8080/secret
# Expected: 401 Unauthorized with session expired page and cleared cookie

# 6. Test authentication on Server2 (should work identically)
curl -i -H "Cookie: $COOKIE" http://127.0.0.1:8083/secret
```

### **Browser Interaction Testing - Dual Server Validation**

#### **Browser Compatibility Check - Both Servers**

1. **Server1 (Production) Testing:**

   - Navigate to `http://127.0.0.1:8080`
   - Expected: Blue-themed page with authentication links
   - Check Network tab for HTTP/1.1, proper headers, keep-alive

2. **Server2 (Development) Testing:**

   - Navigate to `http://127.0.0.1:8083` (or 8084)
   - Expected: Orange-themed page with directory listing features
   - Check Network tab for same protocol compliance

3. **Cross-Server Header Validation:**
   - Both should serve correct Content-Type headers
   - Both should handle Connection: keep-alive
   - No CORS errors on either server

#### **Wrong URL Handling - Custom Error Pages**

```bash
# Test custom 404 pages
curl -i http://127.0.0.1:8080/nonexistent  # Server1 blue-themed 404
curl -i http://127.0.0.1:8083/nonexistent  # Server2 orange-themed 404

# Verify error page content differs between servers
curl -s http://127.0.0.1:8080/nonexistent | grep "Server 1"  # Should find match
curl -s http://127.0.0.1:8083/nonexistent | grep "Server 2"  # Should find match
```

#### **Directory Listing - Server Comparison**

**Server1:** Directory listing disabled (production security)
**Server2:** Directory listing enabled on root and /files routes, follows nginx-like behavior (index file precedence)

**Test Cases:**

```bash
# Test 1: Directory listing disabled (Server1)
curl -i http://127.0.0.1:8080/
# Expected: index.html content (directory listing disabled)

# Test 2: nginx-like behavior demonstration (Server2)
# 2a: Index file precedence
curl -i http://127.0.0.1:8083/files/
# Expected: index.html content (index file takes precedence)

# 2b: Directory listing fallback
rm www/server2/index.html
curl -i http://127.0.0.1:8083/files/
# Expected: HTML directory listing with file/folder table
```

**Directory Listing Features:**

- ✅ **Sorted display** - Directories first, then files (alphabetical)
- ✅ **Parent navigation** - ".." link to go up one level
- ✅ **File information** - Name, type, size, last modified
- ✅ **Responsive design** - Clean HTML table with CSS styling
- ✅ **Security** - Hidden files (starting with .) are not shown
- ✅ **Professional look** - Similar to Apache/Nginx directory listings

#### **URL Redirections**

**Q: Try a redirected URL, is it handled properly?**

**A:** Test HTTP redirect functionality with the configured routes:

```json
{
  "path": "/old-page",
  "methods": ["GET"],
  "redirect": "/"
},
{
  "path": "/admin",
  "methods": ["GET"],
  "redirect": "/secret"
}
```

**Test Commands:**

```bash
# Test redirect to homepage
curl -i http://127.0.0.1:8080/old-page
# Expected: HTTP/1.1 302 Found with Location: /

# Test redirect following
curl -L http://127.0.0.1:8080/old-page
# Expected: Final response shows Server 1 homepage

# Test redirect to protected route
curl -i http://127.0.0.1:8080/admin
# Expected: HTTP/1.1 302 Found with Location: /secret

# Browser test (automatic redirect)
# Navigate to: http://127.0.0.1:8080/old-page
# Result: Browser automatically redirects to homepage
```

#### **CGI Testing (Chunked and Unchunked)**

**Q: Check the implemented CGI, does it work properly with chunked and unchunked data?**

**A:** Test CGI script execution with different data encoding:

**CGI Configuration:**

- **Server1**: CGI enabled at `/cgi-bin` route
- **CGI Extension**: `.py` files executed with configured interpreter
- **Configured Path**: `"cgi_path": "python3"` (uses configuration setting)

**Test Commands:**

```bash
# Test CGI with regular unchunked data
curl -i http://127.0.0.1:8080/cgi-bin/hello.py
# Expected: 200 OK with CGI script output

# Test CGI with POST data (unchunked)
curl -i -X POST -d "name=test&value=123" \
  -H "Content-Type: application/x-www-form-urlencoded" \
  http://127.0.0.1:8080/cgi-bin/hello.py

# Test CGI with chunked encoding (proper HTTP/1.1 chunked transfer)
# Server automatically decodes: "5\r\nhello\r\n0\r\n\r\n" → "hello" for CGI
# Method 1: Using netcat to send real chunked data
printf "POST /cgi-bin/hello.py HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n" | nc 127.0.0.1 8080
# Expected: CGI receives "hello" (5 bytes), not the chunk format

# Method 2: Using curl with proper chunked format (if available)
echo -ne "5\r\nhello\r\n0\r\n\r\n" | curl -X POST -H "Transfer-Encoding: chunked" \
  -H "Content-Type: text/plain" --data-binary @- \
  http://127.0.0.1:8080/cgi-bin/hello.py

# Test CGI with Content-Length (normal case)
curl -i -H "Content-Length: 10" \
  -d "test data!" \
  http://127.0.0.1:8080/cgi-bin/hello.py
# Expected: CGI receives exactly "test data!" (10 bytes)

# Test Content-Length validation - excess data (security test)
curl -i -H "Content-Length: 5" \
  -d "this is much longer than 5 bytes" \
  http://127.0.0.1:8080/cgi-bin/hello.py
# Expected: CGI receives only "this " (5 bytes), excess data truncated

# Test Content-Length validation - insufficient data (integrity test)
curl -i -H "Content-Length: 100" \
  -d "short" \
  http://127.0.0.1:8080/cgi-bin/hello.py
# Expected: Connection timeout/error - server waits for remaining bytes
```

### **Port Issues Testing - Comprehensive Audit Coverage**

#### **Q: Configure multiple ports and websites and ensure it is working as expected**

**A:** Our dual-server configuration demonstrates multiple ports per server:

```bash
# Current configuration uses:
# Server1: ports [8080, 8081, 8082]
# Server2: ports [8082, 8083, 8084]

# Test all Server1 ports work
curl -i http://127.0.0.1:8080/  # Primary port
curl -i http://127.0.0.1:8081/  # Secondary port
curl -i http://127.0.0.1:8082/  # Conflict port (may redirect to next available)

# Test all Server2 ports work
curl -i http://127.0.0.1:8083/  # Server2 available port
curl -i http://127.0.0.1:8084/  # Server2 backup port
```

#### **Q: Configure the same port multiple times. The server should find the error**

**A:** **Port Conflict Detection and Resolution:**

```bash
# Test port 8082 conflict resolution
# Both Server1 and Server2 are configured for port 8082
# VirtualHostManager should detect conflict and report it properly

# Start server and check logs for:
cargo run --bin server
# Expected output:
# 🔗 Port Assignments:
# ====================
#   Server1 → ports 8080, 8081, 8082
#   Server2 → ports 8083, 8084 | FAILED: 8082 (already taken by previous virtual host)
```

**Configuration Validation Test:**

```json
{
  "servers": [
    {
      "ports": [8080, 8080, 8080], // Duplicate ports in same server
      "server_name": "test-duplicates"
    }
  ]
}
```

```bash
# Test duplicate port detection
echo '{"servers":[{"host":"127.0.0.1","ports":[8080,8080],"server_name":"duplicate-test","routes":[]}]}' > duplicate_port_test.json
cargo run --bin server duplicate_port_test.json
# Expected: Warning about duplicate ports, auto-resolution
```

#### **Q: Configure multiple servers at the same time with different configurations but with common ports**

**A:** **Cross-Server Port Conflict Handling:**

**Current Setup Demonstrates This:**

- Server1: Production config, ports [8080, 8081, 8082]
- Server2: Development config, ports [8082, 8083, 8084]
- **Common port 8082** causes controlled conflict resolution

**Test Behavior:**

```bash
# Verify both servers run despite port conflicts
cargo run --bin server

# Check server status on all expected ports
netstat -tuln | grep :808  # Should show active listeners

# Test that conflicted ports auto-resolve
# Server1 gets 8080, 8081, 8082
# Server2 gets 8083, 8084 (8082 conflict resolved)

curl -i http://127.0.0.1:8080/  # Server1 working
curl -i http://127.0.0.1:8083/  # Server2 working (conflict resolved)
```

**Advanced Configuration Error Testing:**

```bash
# Test invalid configuration with conflicting server names
echo '{"servers":[{"ports":[8080],"server_name":"server1"},{"ports":[8080],"server_name":"server1"}]}' > conflict_test.json
cargo run --bin server conflict_test.json

# Test malformed JSON
echo '{"servers":malformed}' > bad_config.json
cargo run --bin server bad_config.json
# Expected: Graceful error handling and exit

# Test missing required fields
echo '{"servers":[{"host":"127.0.0.1"}]}' > incomplete_config.json
cargo run --bin server incomplete_config.json
# Expected: Configuration validation error
```

#### **Q: Why should the server work if one of the configurations isn't working?**

**A:** **Fault Isolation and Resilient Configuration:**

The server implements **per-server error isolation**:

1. **Individual server failures don't affect others**
2. **Port conflicts are resolved automatically**
3. **Configuration errors are reported but don't crash entire system**
4. **Each server operates independently**

**Demonstration:**

```bash
# Create config with one bad server, one good server
cat > mixed_config.json << EOF
{
  "servers": [
    {
      "host": "127.0.0.1",
      "ports": [8080],
      "server_name": "good-server",
      "routes": [{"path": "/", "methods": ["GET"], "root": "www/server1"}]
    },
    {
      "host": "127.0.0.1",
      "ports": [8081],
      "server_name": "bad-server",
      "routes": [{"path": "/", "methods": ["GET"], "root": "nonexistent-directory"}]
    }
  ]
}
EOF

# Run server - good server should work despite bad server config
cargo run --bin server mixed_config.json

# Test that good server still works
curl -i http://127.0.0.1:8080/  # Should work
# Bad server may show warnings but shouldn't crash entire system
```

This design ensures **high availability** and **fault tolerance** in production environments.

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

#### **Basic Availability Test (99.5% requirement) - Dual Server**

**Q: Use siege with a GET method on an empty page, availability should be at least 99.5% with the command `siege -b [IP]:[PORT]`**

**A:** Test server availability under siege load:

```bash
# Start dual-server configuration (new VirtualHostManager)
cargo run --bin server &

# Expected startup output with new format:
# 🚀 Starting virtual host manager...
# 📊 Virtual Host Configuration:
# ==============================
# Total virtual hosts configured: 2
#
# 🔗 Port Assignments:
# ====================
#   Server1 → ports 8080, 8081, 8082
#   Server2 → ports 8083, 8084 | FAILED: 8082 (already taken by previous virtual host)
#
# ✅ 5 listeners active
# ✅ Virtual host manager ready! Listening for connections...

# Create minimal test pages (empty/simple for performance testing)
echo "" > www/server1/empty.html
echo "" > www/server2/empty.html
echo "<html><body>Test</body></html>" > www/server1/test.html
echo "<html><body>Test</body></html>" > www/server2/test.html

# EXACT AUDIT COMMAND: siege -b [IP]:[PORT] on empty page
siege -b 127.0.0.1:8080/empty.html
# Expected: Availability >= 99.50%

siege -b 127.0.0.1:8083/empty.html
# Expected: Availability >= 99.50%

# Additional comprehensive tests
siege -b -t30s http://127.0.0.1:8080/test.html  # Server1 with time limit
siege -b -t30s http://127.0.0.1:8083/test.html  # Server2 with time limit

# Both servers should show in results:
# Transactions: [number] hits
# Availability: 99.50% or higher
# Elapsed time: [time] secs
# Response time: [time] secs

# Test concurrent dual-server load
siege -b -t30s -f urls.txt

# Create URL list for dual-server testing
cat > urls.txt << EOF
http://127.0.0.1:8080/
http://127.0.0.1:8080/test.html
http://127.0.0.1:8083/
http://127.0.0.1:8083/test.html
http://127.0.0.1:8083/files
EOF

# Run mixed workload test
siege -b -c 50 -t60s -f urls.txt
# Expected: Both servers maintain >= 99.50% availability under concurrent load
```

#### **Memory Leak Detection**

**Q: Check if there is no memory leak (you could use some tools like top)**

**A:** Verify stable memory usage during extended operation:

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

**Q: Check if there is no hanging connection**

**A:** Monitor connection cleanup and verify no connections remain stuck:

```bash
# Method 1: Monitor active connections during siege test
netstat -an | grep :808 | grep ESTABLISHED  # Count all server ports
# Count should not continuously grow during/after tests

# Method 2: Using ss (modern alternative) - more detailed
ss -tuln | grep :808  # Check listening sockets
ss -tan | grep :808 | grep ESTAB  # Check established connections

# Method 3: Monitor connection count over time
watch 'netstat -an | grep :808 | wc -l'  # Should stabilize, not grow infinitely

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
          "cgi_path": "python"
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
├── server/         # Core server and networking (VirtualHostManager)
└── main.rs         # Application entry point
```

## 🔍 Comprehensive Audit Checklist

### **Functional Requirements**

- ✅ **HTTP Server Implementation:** Complete request-response cycle with dual-server architecture
- ✅ **I/O Multiplexing:** Single `mio::Poll` for event-driven I/O across both servers
- ✅ **One Select Rule:** Single poll call handles all connections for optimal performance
- ✅ **One R/W per Client:** Each client gets exactly one operation per event loop iteration
- ✅ **Error Handling:** Comprehensive I/O return value checking with client removal on errors
- ✅ **Event-Driven I/O:** All socket operations go through mio poll system

### **Configuration File**

- ✅ **Dual-Server Configuration:** Server1 (production) + Server2 (development)
- ✅ **Multi-Port Support:** Each server supports multiple ports with conflict resolution
- ✅ **Custom Error Pages:** Three-tier fallback system (custom → static → hardcoded)
- ✅ **Body Size Limits:** Different limits per server (1MB vs 2MB)
- ✅ **Route Configuration:** Per-server route definitions with method restrictions
- ✅ **Configuration Validation:** Startup warnings for missing directories/files

### **Methods and Cookies**

- ✅ **GET Requests:** Working on both servers with appropriate status codes
- ✅ **POST Requests:** Supported with different body limits per server
- ✅ **DELETE Requests:** Server1 allows, Server2 restricts (method permission testing)
- ✅ **Wrong Requests:** Proper 400 Bad Request handling with fallback error pages
- ✅ **File Upload/Download:** Multi-server support with integrity verification
- ✅ **Session System:** Complete authentication with cookie management (30s expiration)

### **Browser Interaction**

- ✅ **Browser Compatibility:** HTTP/1.1 compliance on both servers
- ✅ **Header Validation:** Correct Content-Type, Connection: keep-alive
- ✅ **Wrong URL Handling:** Custom 404 pages with server-specific branding
- ✅ **Directory Listing:** Server1 disabled (security), Server2 enabled (development)
- ✅ **URL Redirections:** Proper redirect handling
- ✅ **CGI Support:** Chunked and unchunked data processing

### **Port Issues**

- ✅ **Multiple Ports:** Each server configured with 3 ports
- ✅ **Duplicate Port Detection:** Automatic conflict resolution with logging
- ✅ **Cross-Server Conflicts:** Port 8082 shared between servers, auto-resolved
- ✅ **Configuration Resilience:** Individual server failures don't crash system
- ✅ **Error Recovery:** Bad configurations isolated per server

### **Siege & Stress Testing**

- ✅ **99.5% Availability:** Both servers tested individually and concurrently
- ✅ **Memory Leak Prevention:** Stable memory usage under extended load
- ✅ **Connection Management:** No hanging connections, proper cleanup
- ✅ **Concurrent Load:** 5000 connection limit with proper scaling
- ✅ **Mixed Workload:** Multi-server, multi-route stress testing

### **Advanced Features**

- ✅ **Fault Tolerance:** Multi-server architecture with independent operation
- ✅ **Security Features:** Path traversal protection, input validation, resource limits
- ✅ **Performance Optimization:** Event-driven architecture, connection reuse
- ✅ **Production Readiness:** Complete logging, error handling, and monitoring

**This dual-server HTTP implementation successfully addresses all audit requirements and demonstrates enterprise-grade architecture with development/production environment separation.**
