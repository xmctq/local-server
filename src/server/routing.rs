use crate::auth::{AuthManager, AuthResult};
use crate::cgi::{CgiHandler, parse_cgi_output};
use crate::error::ErrorPages;
use crate::http::{HttpRequest, HttpResponse, Method};
use crate::http::multipart::handle_file_upload;
use crate::server::file_server::FileServer;
use std::io;
use std::net::SocketAddr;

/// Route an HTTP request and return an HttpResponse
/// This is extracted from server.rs to reduce file size
pub fn route_request(
    request: &HttpRequest,
    client_addr: &SocketAddr,
    server_config: &crate::config::ServerConfig,
    auth_manager: &mut AuthManager,
    cgi_handler: &mut CgiHandler,
    error_pages: &ErrorPages,
) -> Result<HttpResponse, io::Error> {
    // Extract path without query string for route matching
    let request_path = request.uri.split('?').next().unwrap_or(&request.uri);

    // Cleanup expired sessions periodically
    auth_manager.cleanup_expired_sessions();

    // Continue with normal routing logic

    // First check if it's an unknown method
    if let Method::Unknown(_) = request.method {
        // Check if there's a path match but method is unsupported (405 Method Not Allowed)
        let path_matches = server_config
            .routes
            .iter()
            .any(|route| request_path.starts_with(&route.path));

        if path_matches {
            return Ok(HttpResponse::error_with_pages(405, "Method Not Allowed", error_pages));
        } else {
            return Ok(HttpResponse::error_with_pages(404, "Not Found", error_pages));
        }
    }

    // First, find all routes that match the path (ignoring method)
    let matching_routes: Vec<_> = server_config.routes.iter()
        .filter(|route| request_path.starts_with(&route.path))
        .collect();

    // Check if any path matches
    let path_matches = !matching_routes.is_empty();

    // Find the most specific route (longest path) regardless of method
    let best_route = matching_routes.iter()
        .max_by_key(|route| route.path.len());

    // Check if the best route supports the method
    let route = if let Some(best) = best_route {
        let method_match = best.methods.as_ref().map_or(true, |methods|
            methods.iter().any(|m| m.eq_ignore_ascii_case(request.method.as_str())));
        if method_match { Some(best) } else { None }
    } else {
        None
    };

    if let Some(route) = route {
        // Check if route requires authentication (nginx-style auth_request)
        if route.requires_auth.unwrap_or(false) {
            match auth_manager.check_authorization(request) {
                AuthResult::Authorized => {
                    // Continue with normal processing
                }
                AuthResult::Expired(username) => {
                    // Session expired - return auto-logout page
                    return Ok(auth_manager.handle_expired_session(&username));
                }
                AuthResult::Unauthorized => {
                    // No valid session - redirect to login
                    return Ok(HttpResponse::redirect("/login"));
                }
            }
        }

        if let Some(target) = &route.redirect {
            let response = HttpResponse::redirect(target);
            return Ok(response);
        }

        // Handle CGI execution first if configured
        if let (Some(cgi_extension), Some(cgi_path)) = (&route.cgi_extension, &route.cgi_path) {
            // Check if the requested file has the CGI extension
            let mut file_path = &request_path[route.path.len()..]; // Extract the file path from the URI by removing the route prefix
            if file_path.is_empty() || file_path == "/" {
                file_path = route.index.as_deref().unwrap_or("index.html"); // Default to index if no file specified
            }

            // CGI File Extension Check - only execute if the file has the configured CGI extension
            if file_path.ends_with(&format!(".{}", cgi_extension)) {
                // Get the CGI root directory (from config) or default to "cgi-bin"
                let script_path = std::path::Path::new(
                    &route.root.as_ref().unwrap_or(&"cgi-bin".to_string()),
                )
                .join(file_path.trim_start_matches('/')); // Combine root + file path, removing leading "/" to prevent path issues

                // Verify the CGI script file actually exists before trying to execute it
                if script_path.exists() {
                    let query_string = request
                        .uri
                        .find('?') // Find the position of the '?' character in the URI and extract the query string
                        .map(|pos| &request.uri[pos + 1..])
                        .unwrap_or("");

                    // Extract content type for POST requests - CGI needs to know MIME type of incoming data
                    let content_type = request
                        .headers
                        .get("content-type")
                        .map(|s| s.as_str())
                        .unwrap_or("text/plain"); // default to text/plain if not provided

                    // Extract server info
                    let default_host = "localhost:8080".to_string();
                    let host_header = request
                        .headers
                        .get("host")
                        .unwrap_or(&default_host);
                    let parts: Vec<&str> = host_header.split(':').collect();
                    let server_name = parts[0];
                    let server_port = parts.get(1).and_then(|p| p.parse().ok()).unwrap_or(80);

                    // Extract cookies from request headers
                    let cookies = request
                        .headers
                        .get("cookie")
                        .map(|s| s.as_str())
                        .unwrap_or("");

                    // Execute the CGI script with configured interpreter
                    match cgi_handler.execute_simple_with_interpreter(
                        script_path.to_string_lossy().to_string(), // convert path to String for CGI execution
                        request.method.as_str(),
                        query_string,
                        content_type,
                        request.body.clone(),
                        server_name,
                        server_port,
                        &client_addr.ip().to_string(), // Real client IP address (not hardcoded)
                        cookies,
                        Some(cgi_path.as_str()), // Pass the configured interpreter from route config
                    ) {
                        // Handle CGI output or errors
                        Ok(cgi_output) => {
                            // Parse CGI output (headers + body)
                            return Ok(parse_cgi_output(cgi_output));
                        }
                        Err(err) => {
                            println!("CGI execution failed: {}", err);
                            return Ok(HttpResponse::error_with_pages(500, "CGI execution failed", error_pages));
                        }
                    }
                } else {
                    return Ok(HttpResponse::error_with_pages(404, "CGI script not found", error_pages));
                }
            }
        }

        if let Some(root) = &route.root {
            // Handle different HTTP methods appropriately
            match request.method {
                Method::GET | Method::HEAD => {
                    // Compute file path
                    let file_path = &request_path[route.path.len()..];
                    
                    // Get directory listing and index file config from route
                    let allow_directory_listing = route.directory_listing.unwrap_or(false);
                    
                    // Determine what to serve based on path
                    let final_path = if file_path.is_empty() || file_path == "/" {
                        // Empty path means we're accessing the root of this route
                        // Use "/" to tell serve_file_with_options to handle directory/index logic
                        "/"
                    } else {
                        file_path
                    };
                    
                    // Nginx-style behavior:
                    // - If index is specified in config: use that value
                    // - If no index specified: default to "index.html" (Nginx default)
                    // Note: Nginx defaults to "index index.html index.htm;" even without explicit config
                    let index_file = route.index.as_deref().unwrap_or("index.html");

                    match FileServer::serve_file_with_options(root, final_path, allow_directory_listing, index_file) {
                        Ok((contents, mime_type, _status_code)) => {
                            let response = if request.method == Method::HEAD {
                                // HEAD should return headers only, no body
                                HttpResponse::head(&mime_type, contents.len())
                            } else {
                                HttpResponse::ok(&contents, &mime_type)
                            };
                            return Ok(response);
                        }
                        Err(err) => {
                            // Map common errors to proper HTTP status
                            let code = match err.kind() {
                                io::ErrorKind::NotFound => 404,
                                io::ErrorKind::PermissionDenied => 403,
                                io::ErrorKind::InvalidInput => {
                                    // Check if it's a URI too long error
                                    if err.to_string().contains("URI too long") {
                                        414
                                    } else {
                                        400
                                    }
                                }
                                _ => 500, // All other errors map to 500 Internal Server Error
                            };
                            let message = err.to_string();
                            return Ok(HttpResponse::error_with_pages(code, &message, error_pages));
                        }
                    }
                }
                Method::POST => {
                    // Handle POST requests (file upload, form submission, etc.)

                    // Check if this route has file upload configured
                    if let Some(upload_dir) = &route.upload_dir {
                        // This route handles file uploads
                        if let Some(content_type) = request.headers.get("content-type") {
                            if content_type.starts_with("multipart/form-data") {
                                match handle_file_upload(&request.body, content_type, upload_dir) {
                                    Ok(json_response) => {
                                        let mut response = HttpResponse::ok(json_response.as_bytes(), "application/json");
                                        response.headers.insert("Access-Control-Allow-Origin".to_string(), "*".to_string());
                                        response.headers.insert("Access-Control-Allow-Methods".to_string(), "POST, OPTIONS".to_string());
                                        response.headers.insert("Access-Control-Allow-Headers".to_string(), "Content-Type".to_string());
                                        return Ok(response);
                                    }
                                    Err(error) => {
                                        let error_json = format!(r#"{{"success": false, "message": "{}"}}"#, error);
                                        let mut response = HttpResponse::ok(error_json.as_bytes(), "application/json");
                                        response.status_code = 400;
                                        response.reason_phrase = "Bad Request".to_string();
                                        return Ok(response);
                                    }
                                }
                            }
                        }
                        return Ok(HttpResponse::error_with_pages(400, "Invalid upload request", error_pages));
                    }
                    
                    // Check if this is a multipart file upload (fallback to root if no upload_dir)
                    if let Some(content_type) = request.headers.get("content-type") {
                        if content_type.starts_with("multipart/form-data") {
                            match handle_file_upload(&request.body, content_type, root) {
                                Ok(message) => {
                                    return Ok(HttpResponse::ok(message.as_bytes(), "text/plain"));
                                }
                                Err(error) => {
                                    return Ok(HttpResponse::error_with_pages(400, &error, error_pages));
                                }
                            }
                        }
                    }

                    // For non-multipart POST requests, treat like GET (serve static files)
                    let file_path = &request_path[route.path.len()..];
                    
                    // Don't default to index.html here - let serve_file_with_options handle it
                    
                    // Get directory listing and index file config from route
                    let allow_directory_listing = route.directory_listing.unwrap_or(false);
                    let index_file = route.index.as_deref().unwrap_or("index.html");

                    match FileServer::serve_file_with_options(root, file_path, allow_directory_listing, index_file) {
                        Ok((contents, mime_type, _status_code)) => {
                            let response = HttpResponse::ok(&contents, &mime_type);
                            return Ok(response);
                        }
                        Err(err) => {
                            let code = match err.kind() {
                                io::ErrorKind::NotFound => 404,
                                io::ErrorKind::PermissionDenied => 403,
                                io::ErrorKind::InvalidInput => {
                                    // Check if it's a URI too long error
                                    if err.to_string().contains("URI too long") {
                                        414
                                    } else {
                                        400
                                    }
                                }
                                _ => 500,
                            };
                            let message = err.to_string();
                            return Ok(HttpResponse::error_with_pages(code, &message, error_pages));
                        }
                    }
                }
                Method::PUT => {
                    // Handle PUT requests (file upload/replacement)
                    
                    // Check if this route has upload_dir configured (for file uploads)
                    if let Some(upload_dir) = &route.upload_dir {
                        // Handle multipart file upload for PUT (same as POST)
                        if let Some(content_type) = request.headers.get("content-type") {
                            if content_type.starts_with("multipart/form-data") {
                                match handle_file_upload(&request.body, content_type, upload_dir) {
                                    Ok(json_response) => {
                                        let mut response = HttpResponse::ok(json_response.as_bytes(), "application/json");
                                        response.headers.insert("Access-Control-Allow-Origin".to_string(), "*".to_string());
                                        response.headers.insert("Access-Control-Allow-Methods".to_string(), "PUT, OPTIONS".to_string());
                                        response.headers.insert("Access-Control-Allow-Headers".to_string(), "Content-Type".to_string());
                                        return Ok(response);
                                    }
                                    Err(error) => {
                                        let error_json = format!(r#"{{"success": false, "message": "{}"}}"#, error);
                                        let mut response = HttpResponse::ok(error_json.as_bytes(), "application/json");
                                        response.status_code = 400;
                                        response.reason_phrase = "Bad Request".to_string();
                                        return Ok(response);
                                    }
                                }
                            }
                        }
                    }
                    
                    // Regular PUT for file replacement (non-multipart)
                    let mut file_path = &request_path[route.path.len()..];
                    if file_path.is_empty() || file_path == "/" {
                        file_path = route.index.as_deref().unwrap_or("index.html");
                    }
                    let full_path = std::path::Path::new(route.root.as_deref().unwrap_or("www"))
                        .join(file_path.trim_start_matches('/'));
                    use std::fs::OpenOptions;
                    use std::io::Write;
                    let mut status_code = 200;
                    let mut created = false;
                    if !full_path.exists() {
                        status_code = 201; // Created
                        created = true;
                    }
                    match OpenOptions::new()
                        .write(true)
                        .create(true)
                        .truncate(true)
                        .open(&full_path)
                    {
                        Ok(mut file) => {
                            if let Err(_e) = file.write_all(&request.body) {
                                return Ok(HttpResponse::error_with_pages(500, "Failed to write file", error_pages));
                            }
                            let msg = if created {
                                "File created"
                            } else {
                                "File replaced"
                            };
                            let mut response = HttpResponse::ok(msg.as_bytes(), "text/plain");
                            response.status_code = status_code;
                            return Ok(response);
                        }
                        Err(e) => {
                            use std::io::ErrorKind;
                            let code = match e.kind() {
                                ErrorKind::PermissionDenied => 403,
                                _ => 500,
                            };
                            let msg = match code {
                                403 => "Permission denied",
                                _ => "Internal server error",
                            };
                            return Ok(HttpResponse::error_with_pages(code, msg, error_pages));
                        }
                    }
                }
                Method::DELETE => {
                    // Handle DELETE requests (file deletion)
                    // Compute file path
                    let file_path = &request_path[route.path.len()..];
                    if file_path.is_empty() || file_path == "/" {
                        return Ok(HttpResponse::error(400, "Bad Request: No file specified"));
                    }
                    
                    // Security: prevent directory traversal
                    if file_path.contains("..") || file_path.starts_with('.') {
                        return Ok(HttpResponse::error(403, "Forbidden"));
                    }
                    
                    let full_path = std::path::Path::new(route.root.as_deref().unwrap_or("www"))
                        .join(file_path.trim_start_matches('/'));
                    
                    // Security: verify it's a file, not a directory
                    if full_path.is_dir() {
                        return Ok(HttpResponse::error(403, "Forbidden: Cannot delete directories"));
                    }
                    
                    match std::fs::remove_file(&full_path) {
                        Ok(_) => {
                            // Return JSON response for modern APIs
                            let filename = full_path.file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("unknown");
                            let response_body = format!(r#"{{"success": true, "deleted": "{}"}}"#, filename);
                            return Ok(HttpResponse::ok(response_body.as_bytes(), "application/json"));
                        }
                        Err(e) => {
                            use std::io::ErrorKind;
                            let code = match e.kind() {
                                ErrorKind::NotFound => 404,
                                ErrorKind::PermissionDenied => 403,
                                _ => 500,
                            };
                            let msg = match code {
                                404 => "File not found",
                                403 => "Permission denied",
                                _ => "Internal server error",
                            };
                            return Ok(HttpResponse::error_with_pages(code, msg, error_pages));
                        }
                    }
                }
                Method::OPTIONS => {
                    // Handle OPTIONS requests (CORS preflight, method discovery)
                    return Ok(HttpResponse::options_response());
                }
                Method::Unknown(_) => {
                    // This should not reach here as we handle Unknown methods earlier
                    return Ok(HttpResponse::error_with_pages(405, "Method Not Allowed", error_pages));
                }
            }
        }

    }

    // If path matches but method doesn't, return 405 Method Not Allowed
    if path_matches {
        return Ok(HttpResponse::error_with_pages(405, "Method Not Allowed", error_pages));
    }

    Ok(HttpResponse::error_with_pages(404, "Not Found", error_pages))
}