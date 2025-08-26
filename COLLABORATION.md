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
│   │   ├── request.rs   # 🔄 TODO: Request parsing  
│   │   └── response.rs  # 🔄 TODO: Response building
│   ├── server/
│   │   ├── mod.rs       # Server module structure ✅ DONE
│   │   ├── server.rs    # Main event loop ✅ DONE
│   │   ├── socket.rs    # Socket management ✅ DONE
│   │   ├── connection.rs # Connection handling ✅ DONE
│   │   ├── event_manager.rs # Cross-platform I/O ✅ DONE
│   │   └── file_server.rs # Static file serving ✅ DONE
│   └── cgi/
│       ├── mod.rs       # CGI module structure ✅ DONE
│       ├── handler.rs   # CGI execution ✅ DONE
│       ├── request.rs   # CGI request handling ✅ DONE  
│       ├── interpreter.rs # Script detection ✅ DONE
│       ├── environment.rs # Environment setup ✅ DONE
│       └── utils.rs     # CGI utilities ✅ DONE
├── config.json          # ✅ Example configuration
├── www/                 # Static files directory
└── tests/               # Test files
```

## Work Division Suggestions

### Person A - HTTP Protocol & Parsing
- `src/http/request.rs` - HTTP request parsing
- `src/http/response.rs` - HTTP response building  
- Request/response validation and error handling

### MARYAM - Server & I/O ✅ COMPLETED
- ✅ `src/server/server.rs` - Main event loop with cross-platform I/O
- ✅ `src/server/event_manager.rs` - Cross-platform event polling (mio-based)  
- ✅ `src/server/socket.rs` - Socket management for multiple ports
- ✅ `src/server/connection.rs` - Non-blocking connection handling
- ✅ `src/server/file_server.rs` - Static file serving infrastructure
- ✅ Connection management and cleanup with proper resource handling
- ✅ Borrow checker issues resolved 
- ✅ **Cross-platform support**: Works on Windows, WSL, and Linux (replaced epoll with mio)
- ✅ Token-based event system for efficient I/O multiplexing

### MARYAM - CGI System ✅ COMPLETED  
- ✅ `src/cgi/handler.rs` - Core CGI execution engine
- ✅ `src/cgi/request.rs` - CGI request data structures
- ✅ `src/cgi/interpreter.rs` - Multi-language script detection (Python, PHP, Perl, Ruby, Bash)
- ✅ `src/cgi/environment.rs` - CGI environment variable setup
- ✅ `src/cgi/utils.rs` - URL decoding and utility functions
- ✅ Modular, testable architecture ready for integration

### TODO - Integration & Testing
- Unit tests for CGI components
- Static file server testing  
- Error page creation
- Configuration validation

## INTEGRATION CHECKLIST

### When HTTP Parsing is Ready:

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

#### Step 6: Cross-Platform Support ✅ COMPLETED (MARYAM)
- ✅ Replaced Linux-specific epoll with cross-platform solution
- ✅ Used `mio` crate for cross-platform event loops
- ✅ Test on Windows: `cargo build` works without WSL
- ✅ Test on Linux/WSL: Functionality remains the same  
- ✅ Updated imports from `std::os::unix` to cross-platform equivalents
- ✅ Server now works on Windows (IOCP), Linux (epoll), and macOS (kqueue)

## Key Requirements

1. ✅ **Cross-platform support**: Server works on Windows, Linux, and macOS (mio-based)
2. ✅ **Single thread + event polling**: Uses `mio::Poll` for cross-platform event handling
3. ✅ **Non-blocking I/O**: All socket operations are non-blocking
4. ✅ **Multiple servers**: Supports multiple host:port combinations
5. 🔄 **HTTP/1.1 compliance**: Support GET, POST, DELETE methods (needs HTTP parsing)
6. ✅ **CGI support**: Multi-language CGI implementation ready (Python, PHP, Perl, Ruby, Bash)
7. 🔄 **File uploads**: Handle chunked and content-length requests (needs HTTP parsing)
8. 🔄 **Error pages**: Custom error pages for 400,403,404,405,413,500 (infrastructure ready)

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