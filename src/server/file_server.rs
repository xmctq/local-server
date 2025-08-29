use std::fs;
use std::path::{Path, PathBuf};
use std::io;

/// Handles static file serving
/// TODO: INTEGRATION POINT - This will be called from server.rs route_request() method
/// when serving static files from routes with "root" config
pub struct FileServer;

impl FileServer {
    /// Serve a static file from the given root directory
    /// Returns (file contents, MIME type, HTTP status code)
    pub fn serve_file(root: &str, path: &str) -> io::Result<(Vec<u8>, String, u16)> {
        // Check for path traversal BEFORE any other processing
        if path.contains("..") {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Path traversal attempt",
            ));
        }

        // Check if path is too long (100 character limit after root)
        if path.len() > 100 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "URI too long - path exceeds 100 character limit",
            ));
        }

        // Default to index.html for root
        let requested_path = if path == "/" || path.trim().is_empty() {
            "index.html"
        } else {
            path
        };

        let sanitized_path = Self::sanitize_path(requested_path);
        let mut full_path = PathBuf::from(root).join(&sanitized_path);

        // First check if root directory exists and is accessible
        let root_path = Path::new(root);
        if !root_path.exists() {
            return Err(io::Error::new(io::ErrorKind::Other, "Root directory does not exist"));
        }
        
        // Try to access root directory - this will fail with PermissionDenied if we can't read it
        match root_path.read_dir() {
            Err(e) => match e.kind() {
                io::ErrorKind::PermissionDenied => {
                    return Err(io::Error::new(io::ErrorKind::Other, "Cannot access root directory"));
                },
                _ => {
                    return Err(io::Error::new(io::ErrorKind::Other, "Root directory access error"));
                }
            },
            Ok(_) => {} // Root directory is accessible
        }

        // Check if target path exists
        if !full_path.exists() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "File not found"));
        }

        // If directory, append index.html
        if full_path.is_dir() {
            full_path = full_path.join("index.html");
            if !full_path.exists() {
                return Err(io::Error::new(io::ErrorKind::NotFound, "Index file not found"));
            }
        }

        // Double-check path safety (403) - this is a safety net
        if !Self::is_safe_path(&full_path, root) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "403 Forbidden"));
        }

        // Ensure it's a file and check additional file properties
        if !full_path.is_file() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "Not a file"));
        }

        // Check file metadata for additional validation
        let metadata = match fs::metadata(&full_path) {
            Ok(meta) => meta,
            Err(e) => match e.kind() {
                io::ErrorKind::PermissionDenied => {
                    return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Cannot access file metadata"));
                },
                _ => {
                    return Err(io::Error::new(io::ErrorKind::Other, "File metadata error"));
                }
            }
        };

        // Check if file is too large before attempting to read
        let file_size = metadata.len();
        let size_limit = 100 * 1024 * 1024; // 100MB limit
        if file_size > size_limit {
            return Err(io::Error::new(
                io::ErrorKind::Other, 
                format!("File too large ({} bytes) - refusing to serve (limit: {} bytes)", file_size, size_limit)
            ));
        }

        // Read file contents - this can generate various errors
        let contents = match fs::read(&full_path) {
            Ok(data) => data,
            Err(e) => match e.kind() {
                io::ErrorKind::PermissionDenied => {
                    return Err(io::Error::new(io::ErrorKind::PermissionDenied, "File permission denied"));
                },
                io::ErrorKind::NotFound => {
                    return Err(io::Error::new(io::ErrorKind::NotFound, "File not found during read"));
                },
                io::ErrorKind::InvalidData => {
                    // This can happen with corrupted files or invalid unicode
                    return Err(io::Error::new(io::ErrorKind::Other, "File contains invalid data"));
                },
                io::ErrorKind::OutOfMemory => {
                    return Err(io::Error::new(io::ErrorKind::Other, "Server out of memory"));
                },
                _ => {
                    return Err(io::Error::new(io::ErrorKind::Other, "File read error"));
                }
            }
        };

        // Determine MIME type
        let mime_type = Self::get_mime_type(&full_path);

        // Additional validation for text files to catch encoding issues
        if mime_type.starts_with("text/") || mime_type == "application/javascript" || mime_type == "application/json" {
            // Try to validate UTF-8 for text files
            if let Err(_) = std::str::from_utf8(&contents) {
                // If it's supposed to be text but isn't valid UTF-8, it might be corrupted
                return Err(io::Error::new(
                    io::ErrorKind::Other, 
                    "Text file contains invalid UTF-8 encoding"
                ));
            }
        }

        Ok((contents, mime_type, 200))
    }

    fn sanitize_path(path: &str) -> String {
        let path = path.trim_start_matches('/');
        let components: Vec<&str> = path
            .split('/')
            .filter(|component| !component.is_empty()) // Only filter empty components, not ".."
            .collect();
        components.join("/")
    }

    /// Check if the resolved path is within the allowed root directory
    fn is_safe_path(path: &Path, root: &str) -> bool {
        // .canonicalize() resolves the absolute path
        match (path.canonicalize(), Path::new(root).canonicalize()) {
            (Ok(resolved_path), Ok(resolved_root)) => {
                resolved_path.starts_with(resolved_root)
            }
            _ => false, // If we can't resolve paths, err on the side of caution
        }
    }

    /// Determine MIME type based on file extension
    fn get_mime_type(path: &Path) -> String {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("html") | Some("htm") => "text/html".to_string(),
            Some("css") => "text/css".to_string(),
            Some("js") => "application/javascript".to_string(),
            Some("json") => "application/json".to_string(),
            Some("png") => "image/png".to_string(),
            Some("jpg") | Some("jpeg") => "image/jpeg".to_string(),
            Some("gif") => "image/gif".to_string(),
            Some("svg") => "image/svg+xml".to_string(),
            Some("txt") => "text/plain".to_string(),
            Some("pdf") => "application/pdf".to_string(),
            _ => "application/octet-stream".to_string(), // Default binary type
        }
    }

    /// Check if a directory should show listings
    pub fn should_show_directory_listing(_path: &str) -> bool {
        // For now, never show directory listings for security
        // This can be made configurable later based on route config
        false
    }
}