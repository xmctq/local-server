use std::fs; // for file operations
use std::path::{Path, PathBuf}; // path manipulation
use std::io;

/// Handles static file serving
/// TODO: INTEGRATION POINT - This will be called from server.rs route_request() method
/// when serving static files from routes with "root" config
pub struct FileServer;

impl FileServer {
    /// Serve a static file from the given root directory - Returns the file contents and MIME type
    pub fn serve_file(root: &str, path: &str) -> io::Result<(Vec<u8>, String)> {

    let requested_path = if path == "/" || path.trim().is_empty() {
        "index.html"
    } else {
        path
    };
        
        // Security: prevent directory traversal attacks (e.g., ../etc/passwd) - For example, /images/../secret.txt would become secret.txt
        let sanitized_path = Self::sanitize_path(requested_path);
        let mut full_path = PathBuf::from(root).join(&sanitized_path);
        
         if full_path.is_dir() {
        full_path = full_path.join("index.html");
    }
        // Make sure we're not serving files outside the root directory
        if !Self::is_safe_path(&full_path, root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Path traversal attempt blocked"
            ));
        }

        // Check if file exists and is actually a file (not a directory)
        if !full_path.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "File not found or is a directory"
            ));
        }

        // Read file contents
        let contents = fs::read(&full_path)?;
        
        // Determine MIME type based on file extension
        let mime_type = Self::get_mime_type(&full_path);
        
        Ok((contents, mime_type))
    }

 fn sanitize_path(path: &str) -> String {
    let path = path.trim_start_matches('/');
    let components: Vec<&str> = path
        .split('/')
        .filter(|component| !component.is_empty() && *component != "..")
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