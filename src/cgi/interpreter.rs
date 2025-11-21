use std::ffi::OsStr; // type used to represent operating system strings - work with file extensions in a safe, cross-platform way
use std::io; 
use std::path::Path;

/// Determine what interpreter to use for a script based on configuration or file extension
pub fn get_interpreter(script_path: &str, configured_interpreter: Option<&str>) -> Result<Option<String>, io::Error> {
    let path = Path::new(script_path);
    
    // Check if file exists
    if !path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("CGI script not found: {}", script_path)
        ));
    }

    // Priority 1: Use configured interpreter if provided (cross-platform)
    if let Some(interpreter) = configured_interpreter {
        return Ok(Some(interpreter.to_string()));
    }

    // Priority 2: Fall back to cross-platform defaults based on extension
    match path.extension().and_then(OsStr::to_str) {
        Some("py") => {
            // Cross-platform Python detection
            if cfg!(target_os = "windows") {
                Ok(Some("python".to_string())) // Windows: use PATH or file association
            } else {
                Ok(Some("python3".to_string())) // Unix: explicit python3
            }
        }
        Some("php") => Ok(Some("php".to_string())),
        Some("pl") => Ok(Some("perl".to_string())),
        Some("rb") => Ok(Some("ruby".to_string())),
        Some("sh") => {
            if cfg!(target_os = "windows") {
                Ok(Some("bash".to_string())) // Windows: requires WSL/Git Bash
            } else {
                Ok(Some("bash".to_string())) // Unix: native bash
            }
        }
        _ => {
            // For unknown extensions, try direct execution
            // This works on Unix with proper shebang + permissions
            // On Windows, this will likely fail for scripts
            Ok(None)
        }
    }
}

