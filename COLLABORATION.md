# HTTP Server Project - Team Collaboration Guide

## Project Structure

```
localhost/
├── src/
│   ├── main.rs          # Entry point
│   ├── lib.rs           # Library exports
│   ├── config/mod.rs    # Configuration parsing 
│   ├── error/mod.rs     # Error handling   
│   ├── http/
│   │   ├── mod.rs       # HTTP types 
│   │   ├── request.rs   # 🔄 TODO: Request parsing (done)
│   │   └── response.rs  # 🔄 TODO: Response building
│   ├── server/mod.rs    # 🔄 TODO: Main server logic(done;missing the request part)
│   └── cgi/mod.rs       # 🔄 TODO: CGI execution (done)
├── config.json          # Example configuration
├── www/                 # Static files directory
└── tests/               # Test files
```

## Work Division Suggestions

### Person A - HTTP Protocol & Parsing
- `src/http/request.rs` - HTTP request parsing
- `src/http/response.rs` - HTTP response building  
- Request/response validation and error handling

### MARYAM - Server & I/O ✅ COMPLETED
- ✅ `src/server/mod.rs` - Main event loop with epoll
- ✅ Non-blocking I/O handling
- ✅ Socket management for multiple ports
- ✅ Static file serving infrastructure
- ✅ Connection management and cleanup
- ✅ Borrow checker issues resolved
- ✅ Cross-platform compilation (WSL tested)

### Shared Work
- `src/cgi/mod.rs` - CGI implementation
- Testing and error page creation
- Configuration validation

## INTEGRATION CHECKLIST

### When HTTP Parsing is Ready (Person A → MARYAM Integration):

#### Step 1: Import HTTP Types
- [ ] Uncomment imports in `src/server/server.rs` lines 8-9:
  ```rust
  use crate::http::request::HttpRequest;
  use crate::http::response::HttpResponse;
  ```

#### Step 2: Replace Temporary Request Processing
- [ ] Replace code block in `src/server/server.rs` lines 133-158 with actual HTTP parsing
- [ ] Use `HttpRequest::parse(&request_str)` to parse requests
- [ ] Handle parsing errors with 400 Bad Request responses

#### Step 3: Add Request Routing Method
- [ ] Add `route_request()` method to Server struct (template in comments lines 195-205)
- [ ] Implement route matching based on `config.json` routes
- [ ] Handle different route types:
  - [ ] Static files (use existing `FileServer::serve_file()`)
  - [ ] CGI execution
  - [ ] File uploads
  - [ ] Redirects

#### Step 4: Add Error Handling Method  
- [ ] Add `send_error_and_close()` method (template in comments lines 208-214)
- [ ] Use `HttpResponse::error()` for proper HTTP error responses

#### Step 5: Test Integration
- [ ] Test basic HTTP requests: `curl http://localhost:8080`
- [ ] Test static file serving: `curl http://localhost:8080/index.html`
- [ ] Test error handling: `curl http://localhost:8080/nonexistent`
- [ ] Test POST requests and uploads

#### Step 6: Cross-Platform Support (MARYAM)
- [ ] Replace Linux-specific epoll with cross-platform solution
- [ ] Options:
  - [ ] Use `mio` crate for cross-platform event loops
  - [ ] Or implement Windows IOCP alongside Linux epoll
  - [ ] Or use `tokio` for async runtime (major refactor)
- [ ] Test on Windows: `cargo build` should work without WSL
- [ ] Test on Linux/WSL: Ensure functionality remains the same
- [ ] Update imports from `std::os::unix` to cross-platform equivalents

## Key Requirements

1. **Cross-platform support**: Server must work on both Windows and Unix/Linux systems
2. **Single thread + epoll**: Use `libc::epoll_wait()` for event handling (Linux) or equivalent (Windows)
2. **Non-blocking I/O**: All socket operations must be non-blocking
3. **Multiple servers**: Support multiple host:port combinations
4. **HTTP/1.1 compliance**: Support GET, POST, DELETE methods
5. **CGI support**: At least one CGI implementation (Python/PHP)
6. **File uploads**: Handle chunked and content-length requests
7. **Error pages**: Custom error pages for 400,403,404,405,413,500

## Getting Started

1. `cargo build` - Build the project
2. `cargo run config.json` - Run with config file
3. Test with `curl http://localhost:8080`

## Testing

Create tests in the `tests/` directory. Use `siege` for stress testing:
```bash
siege -b 127.0.0.1:8080
```

Target: 99.5% availability under load.

## Git Workflow

1. Create feature branches: `git checkout -b feature/http-parsing`
2. Make small, focused commits
3. Test before pushing
4. Merge when both parts work together