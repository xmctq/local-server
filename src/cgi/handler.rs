use std::io::{self, Write};
use std::process::{Command, Stdio};

use crate::cgi::environment;
use crate::cgi::interpreter;
use crate::cgi::request::CgiRequest;

pub struct CgiHandler {
    #[allow(dead_code)]
    pub cgi_timeout: u64, // Timeout in seconds
}

impl CgiHandler {
    pub fn new() -> Self {
        CgiHandler {
            cgi_timeout: 30, // 30 second default timeout
        }
    }

    /// Run the CGI script and return the output
    pub fn execute_cgi(&self, request: &CgiRequest) -> Result<Vec<u8>, io::Error> {
        self.execute_cgi_with_interpreter(request, None)
    }

    /// Run the CGI script with a specific configured interpreter
    pub fn execute_cgi_with_interpreter(&self, request: &CgiRequest, configured_interpreter: Option<&str>) -> Result<Vec<u8>, io::Error> {
        // 1. Determine the interpreter for the script - prioritize configured interpreter
        let interpreter = interpreter::get_interpreter(&request.script_path, configured_interpreter)?;

        // 2. Set up the command - If an interpreter is needed, build the command - python3 script.py
        let mut command = if let Some(interp) = interpreter {
            let mut cmd = Command::new(interp);
            cmd.arg(&request.script_path);
            cmd
        } else {
            // Script is executable by itself - ./script.sh
            Command::new(&request.script_path)
        };

        // 3. Set up environment variables
        environment::setup_environment(&mut command, request);

        // 4. Configure stdin/stdout
        command.stdin(Stdio::piped()); // For sending request body (POST data) to script
        command.stdout(Stdio::piped()); // For capturing script output
        command.stderr(Stdio::piped()); // Capture stderr for error reporting

        // 5. Launch the process
        let mut child = command.spawn()?;

        // 6. Send request body to script's stdin (for POST requests)
        if !request.request_body.is_empty() {
            if let Some(stdin) = child.stdin.as_mut() {
                stdin.write_all(&request.request_body)?;
            }
        }

        // 7. Wait for script to complete and collect output or errors
        let output = child.wait_with_output()?;

        // 8. Check if script executed successfully
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr); // safely convert a Vec<u8> (raw bytes) into a human-readable &str, even if the data is not valid UTF-8.
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!("CGI script failed: {}", stderr),
            ));
        }

        // Return its output (stdout) as a Vec<u8>
        Ok(output.stdout)
    }
}

// Convenience function for creating and executing CGI in one call
impl CgiHandler {
    /// Create a CgiRequest and execute it in one call
    pub fn execute_simple(
        &self,
        script_path: String,
        method: &str,
        query: &str,
        content_type: &str,
        body: Vec<u8>,
        server_name: &str,
        server_port: u16,
        remote_addr: &str,
    ) -> Result<Vec<u8>, io::Error> {
        self.execute_simple_with_interpreter(script_path, method, query, content_type, body, server_name, server_port, remote_addr, None)
    }

    /// Create a CgiRequest and execute it in one call with configured interpreter
    pub fn execute_simple_with_interpreter(
        &self,
        script_path: String,
        method: &str,
        query: &str,
        content_type: &str,
        body: Vec<u8>,
        server_name: &str,
        server_port: u16,
        remote_addr: &str,
        configured_interpreter: Option<&str>,
    ) -> Result<Vec<u8>, io::Error> {
        let request = CgiRequest::new(
            script_path,
            method,
            query,
            content_type,
            body,
            server_name,
            server_port,
            remote_addr,
        );

        self.execute_cgi_with_interpreter(&request, configured_interpreter)
    }
}
