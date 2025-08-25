// TODO: Implement CGI execution
// - Fork process for CGI scripts
// - Set up environment variables (PATH_INFO, etc.)
// - Handle CGI input/output
// - Support at least one CGI language (PHP, Python, etc.)

use std::process::{Command, Stdio};
use std::io;

pub struct CgiHandler {
    // TODO: Add CGI configuration
}

impl CgiHandler {
    pub fn new() -> Self {
        CgiHandler {}
    }

    pub fn execute_cgi(&self, _script_path: &str, _request_body: &[u8]) -> Result<Vec<u8>, io::Error> {
        // TODO: Execute CGI script and return output
        // 1. Fork process
        // 2. Set environment variables
        // 3. Execute script with proper stdin/stdout handling
        todo!("Implement CGI execution")
    }
}