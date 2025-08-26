use std::borrow::Cow;

/// Simple URL decoding without external dependencies
/// Result type is Cow<str> : stands for "Clone on Write" - allows efficient handling of borrowed and owned data (Borrow the original string when possible. Clone it only if necessary)         
pub fn url_decode(input: &str) -> Result<Cow<str>, std::fmt::Error> {

    let mut result = String::new();
    let mut chars = input.chars();
    
    while let Some(ch) = chars.next() {
        match ch {
            '%' => {
                // Get next two characters as hex digits
                let hex: String = chars.by_ref().take(2).collect();
                if hex.len() == 2 {
                    // Convert hex to byte and then to char
                    if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                        result.push(byte as char);
                    } else {
                        // Invalid hex, keep as is
                        result.push(ch);
                        result.push_str(&hex);
                    }
                } else {
                    result.push(ch);
                    result.push_str(&hex);
                }
            }
            // Convert '+' to space
            '+' => result.push(' '),
            // Regular character, keep as is
            _ => result.push(ch),
        }
    }
    
    Ok(Cow::Owned(result))
}

/// Check if a string is a valid CGI script path
pub fn is_valid_script_path(path: &str) -> bool {
    // Basic validation - no directory traversal, reasonable length
    !path.contains("..") && path.len() < 1000 && !path.is_empty()
}

/// Extract file extension from a path
pub fn get_file_extension(path: &str) -> Option<&str> {
    std::path::Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
}