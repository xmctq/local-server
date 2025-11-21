// ✓ Implement CGI execution
// ✓ Fork process for CGI scripts
// ✓ Set up environment variables (PATH_INFO, etc.)
// ✓ Handle CGI input/output
// ✓ Support at least one CGI language (PHP, Python, etc.)

/*
CGI (Common Gateway Interface) Implementation

CGI allows the web server to execute external programs and return their output.
The server communicates with CGI scripts through:
1. Environment variables (request info)
2. Standard input (POST data)  
3. Standard output (response headers + body)

Example CGI script (hello.py):
  #!/usr/bin/env python3
  print("Content-Type: text/html")
  print("")  # Required blank line
  print("<h1>Hello from CGI!</h1>")
*/

mod handler;
mod request;
mod interpreter;
mod environment;
mod utils;

// Public API - re-export the main types
pub use handler::CgiHandler;
pub use utils::parse_cgi_output;