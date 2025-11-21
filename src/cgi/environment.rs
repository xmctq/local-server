use std::process::Command; // used to configure and spawn child processes (running a CGI script)
use crate::cgi::request::CgiRequest;
use crate::cgi::utils;

/// Set up CGI environment variables for the command
pub fn setup_environment(command: &mut Command, request: &CgiRequest) {

    // Standard CGI environment variables
    let env_vars = [
        ("REQUEST_METHOD", request.request_method.as_str()),
        ("QUERY_STRING", request.query_string.as_str()),
        ("CONTENT_TYPE", request.content_type.as_str()),
        ("CONTENT_LENGTH", &request.content_length.to_string()),
        ("SERVER_NAME", request.server_name.as_str()),
        ("SERVER_PORT", &request.server_port.to_string()),
        ("SERVER_SOFTWARE", "localhost-server/0.1.0"),
        ("GATEWAY_INTERFACE", "CGI/1.1"),
        ("SCRIPT_NAME", &request.script_path),
        ("REMOTE_ADDR", request.remote_addr.as_str()),
        ("HTTP_COOKIE", request.cookies.as_str()), // Pass cookies to CGI script
    ];

    // Set all environment variables in the command
    for (key, value) in env_vars.iter() {
        command.env(key, value);
    }

    // Parse query string into individual variables (optional)
    if !request.query_string.is_empty() {
        set_query_variables(command, &request.query_string);
    }
}

/// Parse query string and set as environment variables
fn set_query_variables(command: &mut Command, query_string: &str) {

    for pair in query_string.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            
            // URL decode the values - converts percent-encoded strings back into their original characters. E.g., %20 becomes space
            // Result type is Cow<str> : stands for "Clone on Write" - allows efficient handling of borrowed and owned data (Borrow the original string when possible. Clone it only if necessary)
            let decoded_key = utils::url_decode(key).unwrap_or_else(|_| key.into());
            let decoded_value = utils::url_decode(value).unwrap_or_else(|_| value.into());
            
            // Set as environment variable with QUERY_ prefix - QUERY_<UPPERCASE_KEY> = decoded value. Example: QUERY_USER_ID = 42
            command.env(format!("QUERY_{}", decoded_key.to_uppercase()), decoded_value.as_ref());
        }
    }
}