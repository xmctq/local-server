use std::ffi::OsStr; // type used to represent operating system strings - work with file extensions in a safe, cross-platform way
use std::io; 
use std::path::Path;

/// Determine what interpreter to use for a script based on file extension
pub fn get_interpreter(script_path: &str) -> Result<Option<&'static str>, io::Error> {
    let path = Path::new(script_path);
    
    // Check if file exists
    if !path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("CGI script not found: {}", script_path)
        ));
    }

    // Determine interpreter based on file extension
    match path.extension().and_then(OsStr::to_str) {
        Some("py") => Ok(Some("python3")),
        Some("php") => Ok(Some("php")),
        Some("pl") => Ok(Some("perl")),
        Some("rb") => Ok(Some("ruby")),
        Some("sh") => Ok(Some("bash")),
        _ => {
            // For executable files or unknown extensions, try to run directly
            Ok(None)
        }
    }
}

/// Check if a script extension is supported
pub fn is_supported_extension(script_path: &str) -> bool {
    let path = Path::new(script_path);
    match path.extension().and_then(OsStr::to_str) {
        Some("py") | Some("php") | Some("pl") | Some("rb") | Some("sh") => true,
        _ => false,
    }
}