# HTTP Server Project - Team Collaboration Guide

## Project Structure

```
localhost/
├── src/
│   ├── main.rs          # Entry point
│   ├── lib.rs           # Library exports
│   ├── config/mod.rs    # Configuration parsing ✅ DONE
│   ├── error/mod.rs     # Error handling ✅ DONE  
│   ├── http/
│   │   ├── mod.rs       # HTTP types ✅ DONE
│   │   ├── request.rs   # 🔄 TODO: Request parsing
│   │   └── response.rs  # 🔄 TODO: Response building
│   ├── server/mod.rs    # 🔄 TODO: Main server logic
│   └── cgi/mod.rs       # 🔄 TODO: CGI execution
├── config.json          # ✅ Example configuration
├── www/                 # Static files directory
└── tests/               # Test files
```

## Work Division Suggestions

### Person A - HTTP Protocol & Parsing
- `src/http/request.rs` - HTTP request parsing
- `src/http/response.rs` - HTTP response building  
- Request/response validation and error handling

### Person B - Server & I/O
- `src/server/mod.rs` - Main event loop with epoll
- Non-blocking I/O handling
- Socket management for multiple ports
- Static file serving

### Shared Work
- `src/cgi/mod.rs` - CGI implementation
- Testing and error page creation
- Configuration validation

## Key Requirements

1. **Single thread + epoll**: Use `libc::epoll_wait()` for event handling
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