use std::fs;
use std::path::{Path, PathBuf};
use std::io;
use chrono::{DateTime, Utc};

/// Handles static file serving and directory listing
/// ✓ INTEGRATION POINT - This is called from routing.rs route_request() method
/// when serving static files from routes with "root" config
pub struct FileServer;

impl FileServer {

    /// Serve a static file or directory listing with configurable options
    /// Returns (file contents, MIME type, HTTP status code)
    pub fn serve_file_with_options(
        root: &str,
        path: &str,
        allow_directory_listing: bool,
        index_file: &str
    ) -> io::Result<(Vec<u8>, String, u16)> {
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

        // Sanitize the requested path first (don't substitute index yet)
        let sanitized_path = Self::sanitize_path(path);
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

        // Handle directory requests (Nginx-style behavior)
        if full_path.is_dir() {
            // First, try to serve index file if configured (regardless of directory_listing setting)
            if !index_file.is_empty() {
                let index_path = full_path.join(index_file);
                if index_path.exists() && index_path.is_file() {
                    // Index file found - serve it (Nginx always prefers index over listing)
                    full_path = index_path;
                } else {
                    // Index file not found - check directory_listing setting
                    if allow_directory_listing {
                        // Directory listing enabled - show directory contents as fallback
                        let listing_html = Self::generate_directory_listing(&full_path, path)?;
                        return Ok((listing_html.into_bytes(), "text/html".to_string(), 200));
                    } else {
                        // Directory listing disabled and no index - return 403 Forbidden
                        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Directory listing is disabled"));
                    }
                }
            } else {
                // No index file configured - check directory_listing setting
                if allow_directory_listing {
                    // Directory listing enabled - show directory contents
                    let listing_html = Self::generate_directory_listing(&full_path, path)?;
                    return Ok((listing_html.into_bytes(), "text/html".to_string(), 200));
                } else {
                    // Directory listing disabled and no index - return 403 Forbidden
                    return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Directory listing is disabled"));
                }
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

    /// Generate HTML directory listing
    pub fn generate_directory_listing(dir_path: &Path, request_path: &str) -> io::Result<String> {
        let entries = fs::read_dir(dir_path)?;
        let dir_name = request_path.trim_end_matches('/');
        let display_name = if dir_name.is_empty() { "/" } else { dir_name };

        let mut html = format!(
            r#"<!DOCTYPE html>
<html>
<head>
    <title>Directory listing for {}</title>
    <style>
        body {{ font-family: Arial, sans-serif; margin: 40px; }}
        h1 {{ color: #333; }}
        table {{ border-collapse: collapse; width: 100%; }}
        th, td {{ border: 1px solid #ddd; padding: 8px; text-align: left; }}
        th {{ background-color: #f2f2f2; }}
        a {{ text-decoration: none; color: #0066cc; }}
        a:hover {{ text-decoration: underline; }}
        .parent {{ color: #666; }}
    </style>
</head>
<body>
    <h1>Directory listing for {}</h1>
    <table>
        <thead>
            <tr>
                <th>Name</th>
                <th>Type</th>
                <th>Size</th>
                <th>Last Modified</th>
            </tr>
        </thead>
        <tbody>"#,
            display_name, display_name
        );

        // Add parent directory link if not at root
        if !request_path.is_empty() && request_path != "/" {
            let parent_path = if request_path.contains('/') {
                let mut parts: Vec<&str> = request_path.trim_end_matches('/').split('/').collect();
                parts.pop();
                if parts.is_empty() {
                    "/".to_string()
                } else {
                    format!("{}/", parts.join("/"))
                }
            } else {
                "/".to_string()
            };

            html.push_str(&format!(
                r#"            <tr class="parent">
                <td><a href="{}">..</a></td>
                <td>Directory</td>
                <td>-</td>
                <td>-</td>
            </tr>"#,
                parent_path
            ));
        }

        // Collect and sort directory entries
        let mut file_entries = Vec::new();
        let mut dir_entries = Vec::new();

        for entry in entries {
            let entry = entry?;
            let file_name = entry.file_name().to_string_lossy().to_string();
            let file_path = entry.path();

            // Skip hidden files
            if file_name.starts_with('.') {
                continue;
            }

            let metadata = entry.metadata()?;
            let modified = metadata.modified()
                .map(|time| {
                    let datetime: DateTime<Utc> = time.into();
                    datetime.format("%Y-%m-%d %H:%M").to_string()
                })
                .unwrap_or_else(|_| "-".to_string());

            let request_dir = request_path.trim_end_matches('/');
            let href = if request_dir.is_empty() {
                format!("/{}", file_name)
            } else {
                format!("{}/{}", request_dir, file_name)
            };

            if file_path.is_dir() {
                dir_entries.push((file_name, href, "-".to_string(), modified));
            } else {
                let size = Self::format_file_size(metadata.len());
                file_entries.push((file_name, href, size, modified));
            }
        }

        // Sort entries alphabetically
        dir_entries.sort_by(|a, b| a.0.cmp(&b.0));
        file_entries.sort_by(|a, b| a.0.cmp(&b.0));

        // Add directories first
        for (name, href, size, modified) in dir_entries {
            html.push_str(&format!(
                r#"            <tr>
                <td><a href="{}">{}/</a></td>
                <td>Directory</td>
                <td>{}</td>
                <td>{}</td>
            </tr>"#,
                href, name, size, modified
            ));
        }

        // Add files
        for (name, href, size, modified) in file_entries {
            html.push_str(&format!(
                r#"            <tr>
                <td><a href="{}">{}</a></td>
                <td>File</td>
                <td>{}</td>
                <td>{}</td>
            </tr>"#,
                href, name, size, modified
            ));
        }

        html.push_str(
            r#"        </tbody>
    </table>
</body>
</html>"#
        );

        Ok(html)
    }

    /// Format file size in human-readable format
    fn format_file_size(size: u64) -> String {
        const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
        let mut size = size as f64;
        let mut unit_index = 0;

        while size >= 1024.0 && unit_index < UNITS.len() - 1 {
            size /= 1024.0;
            unit_index += 1;
        }

        if unit_index == 0 {
            format!("{} {}", size as u64, UNITS[unit_index])
        } else {
            format!("{:.1} {}", size, UNITS[unit_index])
        }
    }

}