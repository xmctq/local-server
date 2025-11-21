/// Information needed to execute a CGI script
pub struct CgiRequest {
    pub script_path: String,
    pub request_method: String,
    pub query_string: String,
    pub content_type: String,
    pub content_length: usize,
    pub request_body: Vec<u8>,
    pub server_name: String,
    pub server_port: u16,
    pub remote_addr: String,
    pub cookies: String, // Cookie header value
}

impl CgiRequest {
    /// Create a CgiRequest from basic HTTP request info
    pub fn new(
        script_path: String,
        method: &str,
        query: &str,
        content_type: &str,
        body: Vec<u8>,
        server_name: &str,
        server_port: u16,
        remote_addr: &str,
        cookies: &str,
    ) -> Self {
        CgiRequest {
            script_path,
            request_method: method.to_string(),
            query_string: query.to_string(),
            content_type: content_type.to_string(),
            content_length: body.len(),
            request_body: body,
            server_name: server_name.to_string(),
            server_port,
            remote_addr: remote_addr.to_string(),
            cookies: cookies.to_string(),
        }
    }
}