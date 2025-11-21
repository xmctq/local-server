// This part of code handles parsing of multipart/form-data HTTP requests. (file uploads, form submissions with files, etc.)

use std::collections::HashMap;

// Represents a file uploaded in a multipart form
#[derive(Debug, Clone)]
pub struct MultipartFile {
    pub filename: String,     // "photo.jpg"
    #[allow(dead_code)]
    pub content_type: String, // "image/jpeg"
    pub data: Vec<u8>,        // actual file bytes
}

// Represents a parsed multipart form with fields and files
#[derive(Debug, Clone)]
pub struct MultipartForm {
    pub fields: HashMap<String, String>,       // regular form fields
    pub files: HashMap<String, MultipartFile>, // uploaded files
}

impl MultipartForm {
    pub fn new() -> Self {
        Self {
            fields: HashMap::new(),
            files: HashMap::new(),
        }
    }
}

pub struct MultipartParser;

impl MultipartParser {
    pub fn parse(body: &[u8], boundary: &str) -> Result<MultipartForm, String> {

        let mut form = MultipartForm::new();
        let boundary_bytes = format!("--{}", boundary).into_bytes();
        let end_boundary_bytes = format!("--{}--", boundary).into_bytes();

        // Split body by boundary markers (------WebKitFormBoundary...) 
        let parts = Self::split_by_boundary(body, &boundary_bytes)?;

        for part in parts {
            if part.is_empty() {
                continue;
            }

            // Check if this is the end boundary
            if part.starts_with(&end_boundary_bytes[2..]) {
                break;
            }

            Self::parse_part(part, &mut form)?;
        }

        Ok(form)
    }

    // Splits the body into parts based on the boundary
    fn split_by_boundary<'a>(body: &'a [u8], boundary: &[u8]) -> Result<Vec<&'a [u8]>, String> {
        let mut parts = Vec::new();
        let mut start = 0;

        while start < body.len() {
            // Find next boundary
            if let Some(pos) = Self::find_bytes(body, boundary, start) {
                if start != pos {
                    // Extract part between boundaries
                    let part = &body[start..pos];
                    if !part.is_empty() {
                        parts.push(part);
                    }
                }
                // Move past boundary and CRLF
                start = pos + boundary.len();
                // Skip CRLF after boundary
                if start + 1 < body.len() && body[start] == b'\r' && body[start + 1] == b'\n' {
                    start += 2;
                }
            } else {
                // No more boundaries found
                break;
            }
        }

        Ok(parts)
    }

    fn find_bytes(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
        if start >= haystack.len() || needle.is_empty() {
            return None;
        }

        for i in start..=(haystack.len().saturating_sub(needle.len())) {
            if haystack[i..i + needle.len()] == *needle {
                return Some(i);
            }
        }
        None
    }

    // Parses an individual part of the multipart body
    fn parse_part(part: &[u8], form: &mut MultipartForm) -> Result<(), String> {

        // Find the double CRLF that separates headers from body
        let header_end = Self::find_bytes(part, b"\r\n\r\n", 0)
            .ok_or("Invalid multipart part: no header/body separation")?;

        let headers_bytes = &part[..header_end];
        let mut body_bytes = &part[header_end + 4..]; // Skip the \r\n\r\n

        // Strip trailing \r\n from body_bytes (multipart parts end with \r\n before boundary)
        if body_bytes.len() >= 2 && body_bytes[body_bytes.len() - 2..] == [b'\r', b'\n'] {
            body_bytes = &body_bytes[..body_bytes.len() - 2];
        }

        // Parse headers
        let headers_str = String::from_utf8_lossy(headers_bytes);
        let mut content_disposition = None;
        let mut content_type = "application/octet-stream".to_string();

        for line in headers_str.lines() {
            let line = line.trim();
            if line.to_lowercase().starts_with("content-disposition:") {
                content_disposition = Some(line);
            } else if line.to_lowercase().starts_with("content-type:") {
                if let Some(ct) = line.split(':').nth(1) {
                    content_type = ct.trim().to_string();
                }
            }
        }

        // Ensure Content-Disposition header is present or return error
        let cd = content_disposition.ok_or("Missing Content-Disposition header")?;

        // Parse Content-Disposition header
        let (name, filename) = Self::parse_content_disposition(cd)?;

        if let Some(filename) = filename {
            // This is a file field
            let file = MultipartFile {
                filename,
                content_type,
                data: body_bytes.to_vec(),
            };
            form.files.insert(name, file);
        } else {
            // This is a regular form field
            let value = String::from_utf8_lossy(body_bytes).to_string();
            form.fields.insert(name, value);
        }

        Ok(())
    }

    // Extracts name and filename
    fn parse_content_disposition(header: &str) -> Result<(String, Option<String>), String> {
        let mut name = None;
        let mut filename = None;

        // Split by semicolons and parse each part
        for part in header.split(';') {
            let part = part.trim();

            if part.starts_with("name=") {
                name = Some(Self::parse_quoted_value(&part[5..])?);
            } else if part.starts_with("filename=") {
                filename = Some(Self::parse_quoted_value(&part[9..])?);
            }
        }

        let name = name.ok_or("Missing name in Content-Disposition")?;
        Ok((name, filename))
    }

    fn parse_quoted_value(value: &str) -> Result<String, String> {
        let value = value.trim();

        if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
            Ok(value[1..value.len() - 1].to_string())
        } else {
            Ok(value.to_string())
        }
    }
}

// Gets boundary from Content-Type header 
pub fn extract_boundary(content_type: &str) -> Option<String> {
    // Parse boundary from Content-Type header
    // Example: "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZu0gW"
    for part in content_type.split(';') {
        let part = part.trim();
        if part.starts_with("boundary=") {
            let boundary = &part[9..];
            // Remove quotes if present
            if boundary.starts_with('"') && boundary.ends_with('"') && boundary.len() >= 2 {
                return Some(boundary[1..boundary.len() - 1].to_string());
            } else {
                return Some(boundary.to_string());
            }
        }
    }
    None
}

use std::fs;
use std::path::Path;
use std::io;

impl MultipartForm {
    /// Handle file upload by saving all files to the specified directory
    pub fn save_files_to_directory(&self, upload_dir: &str) -> Result<Vec<String>, io::Error> {
        // Create upload directory if it doesn't exist
        let upload_path = Path::new(upload_dir);
        if !upload_path.exists() {
            fs::create_dir_all(upload_path)
                .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied,
                    format!("Failed to create upload directory: {}", e)))?;
        }

        let mut saved_files = Vec::new();

        // Save each uploaded file
        for (field_name, file) in &self.files {
            // Sanitize filename to prevent directory traversal
            let safe_filename = Self::sanitize_filename(&file.filename);
            let file_path = upload_path.join(&safe_filename);

            // Write file to disk
            fs::write(&file_path, &file.data)
                .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied,
                    format!("Failed to save file {}: {}", safe_filename, e)))?;

            saved_files.push(format!("{}:{}", field_name, safe_filename));
        }

        Ok(saved_files)
    }

    fn sanitize_filename(filename: &str) -> String {
        // Remove path components and dangerous characters
        let filename = filename.replace(['/', '\\'], "_").replace("..", "_");
        let filename = filename.chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-'))
            .collect::<String>();

        // Ensure filename is not empty and has reasonable length
        if filename.is_empty() {
            "uploaded_file".to_string()
        } else if filename.len() > 255 {
            filename[..255].to_string()
        } else {
            filename
        }
    }
}

/// Parse multipart form data from an HTTP request and save files
pub fn handle_file_upload(request_body: &[u8], content_type: &str, upload_dir: &str) -> Result<String, String> {
    // Extract boundary from Content-Type header
    let boundary = extract_boundary(content_type)
        .ok_or("Missing boundary in Content-Type header".to_string())?;

    // Parse multipart form data
    let form = MultipartParser::parse(request_body, &boundary)?;

    // Save files to directory
    let saved_files = form.save_files_to_directory(upload_dir)
        .map_err(|e| e.to_string())?;

    // Return JSON response
    if saved_files.is_empty() {
        Ok(r#"{"success": false, "message": "No files uploaded", "files": []}"#.to_string())
    } else {
        // Build JSON array of filenames
        let files_json: Vec<String> = saved_files.iter()
            .map(|f| format!(r#"{{"filename": "{}"}}"#, f))
            .collect();
        
        Ok(format!(
            r#"{{"success": true, "message": "Successfully uploaded {} file(s)", "files": [{}]}}"#,
            saved_files.len(),
            files_json.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_multipart_parsing() {
        let boundary = "----WebKitFormBoundary7MA4YWxkTrZu0gW";
        let body = format!(
            "------WebKitFormBoundary7MA4YWxkTrZu0gW\r\n\
             Content-Disposition: form-data; name=\"field1\"\r\n\r\n\
             value1\r\n\
             ------WebKitFormBoundary7MA4YWxkTrZu0gW\r\n\
             Content-Disposition: form-data; name=\"file\"; filename=\"test.txt\"\r\n\
             Content-Type: text/plain\r\n\r\n\
             file content here\r\n\
             ------WebKitFormBoundary7MA4YWxkTrZu0gW--\r\n"
        );

        let result = MultipartParser::parse(body.as_bytes(), boundary);
        assert!(result.is_ok());

        let form = result.unwrap();
        assert_eq!(form.fields.get("field1"), Some(&"value1".to_string()));
        assert!(form.files.contains_key("file"));

        let file = form.files.get("file").unwrap();
        assert_eq!(file.filename, "test.txt");
        assert_eq!(file.content_type, "text/plain");
        assert_eq!(String::from_utf8_lossy(&file.data), "file content here");
    }

    #[test]
    fn test_boundary_extraction() {
        let content_type = "multipart/form-data; boundary=----WebKitFormBoundary7MA4YWxkTrZu0gW";
        let boundary = extract_boundary(content_type);
        assert_eq!(
            boundary,
            Some("----WebKitFormBoundary7MA4YWxkTrZu0gW".to_string())
        );

        let content_type2 = "multipart/form-data; boundary=\"test-boundary\"";
        let boundary2 = extract_boundary(content_type2);
        assert_eq!(boundary2, Some("test-boundary".to_string()));
    }
}
