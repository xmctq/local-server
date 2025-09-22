use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;
use crate::http::{HttpRequest, HttpResponse};

/// Authentication result
#[derive(Debug, Clone)]
pub enum AuthResult {
    Authorized,
    Unauthorized,
    Expired(String), // Contains the username of the expired session
}

/// Session information
#[derive(Debug, Clone)]
pub struct Session {
    pub token: String,
    pub username: String,
    #[allow(dead_code)]
    pub created_at: u64,
    pub expires_at: u64,
}

impl Session {
    pub fn new(username: String) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("Time went backwards")
            .as_secs();
        
        Session {
            token: Uuid::new_v4().to_string(),
            username,
            created_at: now,
            expires_at: now + 30, // 5 minutes = 300 seconds
        }
    }

    pub fn is_expired(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("Time went backwards")
            .as_secs();
        
        now > self.expires_at
    }
}

/// Authentication manager
pub struct AuthManager {
    sessions: HashMap<String, Session>,
    // Hardcoded credentials - in production, this would be a proper user store
    users: HashMap<String, String>,
}

impl AuthManager {
    pub fn new() -> Self {
        let mut users = HashMap::new();
        users.insert("admin".to_string(), "password123".to_string());
        
        AuthManager {
            sessions: HashMap::new(),
            users,
        }
    }

    /// Parse login form data from request body
    pub fn parse_login_form(body: &[u8]) -> HashMap<String, String> {
        let mut form_data = HashMap::new();
        
        // Convert body to string
        if let Ok(body_str) = std::str::from_utf8(body) {
            // Parse application/x-www-form-urlencoded data
            for pair in body_str.split('&') {
                if let Some(eq_pos) = pair.find('=') {
                    let key = &pair[..eq_pos];
                    let value = &pair[eq_pos + 1..];
                    
                    // URL decode key and value
                    if let (Ok(decoded_key), Ok(decoded_value)) = 
                        (Self::url_decode(key), Self::url_decode(value)) {
                        form_data.insert(decoded_key, decoded_value);
                    }
                }
            }
        }
        
        form_data
    }

    /// URL decode utility function
    fn url_decode(input: &str) -> Result<String, String> {
        let mut bytes = Vec::new();
        let mut chars = input.chars().peekable();
        
        while let Some(ch) = chars.next() {
            match ch {
                '%' => {
                    let hex: String = chars.by_ref().take(2).collect();
                    if hex.len() == 2 {
                        if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                            bytes.push(byte);
                        } else {
                            return Err("Invalid URL encoding: invalid hex sequence".to_string());
                        }
                    } else {
                        return Err("Invalid URL encoding: incomplete hex sequence".to_string());
                    }
                }
                '+' => bytes.push(b' '), // + becomes space in form data
                _ => {
                    let char_str = ch.to_string();
                    bytes.extend_from_slice(char_str.as_bytes());
                }
            }
        }
        
        String::from_utf8(bytes)
            .map_err(|_| "Invalid URL encoding: result is not valid UTF-8".to_string())
    }

    /// Authenticate user and create session
    pub fn authenticate(&mut self, username: &str, password: &str) -> Option<Session> {
        if let Some(stored_password) = self.users.get(username) {
            if stored_password == password {
                let session = Session::new(username.to_string());
                let token = session.token.clone();
                self.sessions.insert(token.clone(), session.clone());
                return Some(session);
            }
        }
        None
    }

    /// Check if request is authorized and handle expired sessions
    pub fn check_authorization(&mut self, request: &HttpRequest) -> AuthResult {
        let cookies = request.cookies();
        
        if let Some(token) = cookies.get("auth_token") {
            // Check if session exists and get its state
            let session_state = if let Some(session) = self.sessions.get(token) {
                if !session.is_expired() {
                    Some((false, session.username.clone())) // Not expired
                } else {
                    Some((true, session.username.clone())) // Expired
                }
            } else {
                None // No session found
            };
            
            match session_state {
                Some((false, _)) => AuthResult::Authorized,
                Some((true, username)) => {
                    // Remove expired session
                    self.sessions.remove(token);
                    AuthResult::Expired(username)
                }
                None => AuthResult::Unauthorized,
            }
        } else {
            AuthResult::Unauthorized
        }
    }

    /// Check if request is authorized (legacy method for backward compatibility)
    #[allow(dead_code)]
    pub fn is_authorized(&mut self, request: &HttpRequest) -> bool {
        matches!(self.check_authorization(request), AuthResult::Authorized)
    }

    /// Handle expired session - return auto-logout page with cleared cookie
    pub fn handle_expired_session(&self, username: &str) -> HttpResponse {
        let body = format!(r#"
<!DOCTYPE html>
<html>
<head>
    <title>Session Expired</title>
    <style>
        body {{ font-family: Arial, sans-serif; max-width: 600px; margin: 50px auto; padding: 20px; text-align: center; }}
        .warning-box {{ background-color: #fff3cd; border: 1px solid #ffeaa7; padding: 20px; margin: 20px 0; border-radius: 5px; }}
        .expired-info {{ background-color: #f8f9fa; border: 1px solid #dee2e6; padding: 15px; margin: 20px 0; border-radius: 5px; }}
        a {{ color: #007bff; text-decoration: none; }}
        a:hover {{ text-decoration: underline; }}
        .login-btn {{ background-color: #007bff; color: white; padding: 10px 20px; text-decoration: none; border-radius: 5px; display: inline-block; margin: 10px; }}
        .login-btn:hover {{ background-color: #0056b3; color: white; }}
    </style>
</head>
<body>
    <div class="warning-box">
        <h1>⏰ Session Expired</h1>
        <p>Hello <strong>{}</strong>, your session has expired for security reasons.</p>
        <p>Please log in again to continue accessing protected content.</p>
    </div>
    
    <div class="expired-info">
        <h3>🔒 Why did this happen?</h3>
        <p>Sessions expire after 5 minutes of inactivity to protect your account.</p>
        <p>Your authentication token has been automatically cleared.</p>
    </div>
    
    <a href="/login" class="login-btn">🔑 Login Again</a>
    <a href="/" class="login-btn">🏠 Go to Home</a>
</body>
</html>"#, username).trim().to_string();

        let mut response = HttpResponse::error(401, "Unauthorized");
        response.body = body.as_bytes().to_vec();
        response.headers.insert("Content-Type".to_string(), "text/html".to_string());

        // Clear the auth_token cookie by setting it to expire immediately
        response.headers.insert(
            "Set-Cookie".to_string(),
            "auth_token=; Path=/; HttpOnly; Max-Age=0".to_string()
        );
        
        response
    }

    /// Clean up expired sessions
    pub fn cleanup_expired_sessions(&mut self) {
        self.sessions.retain(|_, session| !session.is_expired());
    }

    /// Handle logout - remove session and clear cookie
    pub fn handle_logout(&mut self, request: &HttpRequest) -> HttpResponse {
        // Get the token from cookies
        let cookies = request.cookies();
        if let Some(token) = cookies.get("auth_token") {
            // Remove the session from our store
            self.sessions.remove(token);
        }

        // Create logout response with cleared cookie
        let body = r#"
<!DOCTYPE html>
<html>
<head>
    <title>Logged Out</title>
    <style>
        body { font-family: Arial, sans-serif; max-width: 600px; margin: 50px auto; padding: 20px; text-align: center; }
        .success-box { background-color: #d4edda; border: 1px solid #c3e6cb; padding: 20px; margin: 20px 0; border-radius: 5px; }
        a { color: #007bff; text-decoration: none; }
        a:hover { text-decoration: underline; }
    </style>
</head>
<body>
    <div class="success-box">
        <h1>👋 Successfully Logged Out</h1>
        <p>Your session has been terminated and your authentication token has been cleared.</p>
    </div>
    
    <p><a href="/login">Login Again</a></p>
    <p><a href="/">Go to Home</a></p>
</body>
</html>"#.trim();

        let mut response = HttpResponse::ok(body.as_bytes(), "text/html");
        
        // Clear the auth_token cookie by setting it to expire immediately
        response.headers.insert(
            "Set-Cookie".to_string(),
            "auth_token=; Path=/; HttpOnly; Max-Age=0".to_string()
        );
        
        response
    }

    /// Handle login POST request
    pub fn handle_login(&mut self, request: &HttpRequest) -> HttpResponse {
        if request.method != crate::http::Method::POST {
            return HttpResponse::error(405, "Method Not Allowed");
        }

        let form_data = Self::parse_login_form(&request.body);
        println!("📝 Login form data: {:?}", form_data);
        
        let username = form_data.get("username").map(|s| s.as_str()).unwrap_or("");
        let password = form_data.get("password").map(|s| s.as_str()).unwrap_or("");
        
        println!("🔍 Login attempt - Username: '{}', Password length: {}", username, password.len());

        if let Some(session) = self.authenticate(username, password) {
            println!("✅ Authentication successful for user: {}", username);
            // Create successful login response with Set-Cookie header
            let body = format!(r#"
<!DOCTYPE html>
<html>
<head>
    <title>Login Successful</title>
    <style>
        body {{ font-family: Arial, sans-serif; max-width: 600px; margin: 50px auto; padding: 20px; }}
        .token-box {{ background-color: #f8f9fa; border: 1px solid #dee2e6; padding: 15px; margin: 20px 0; border-radius: 5px; }}
        .token {{ font-family: monospace; background-color: #e9ecef; padding: 5px; word-break: break-all; }}
        a {{ color: #007bff; text-decoration: none; }}
        a:hover {{ text-decoration: underline; }}
    </style>
</head>
<body>
    <h1>✅ Login Successful!</h1>
    <p>Welcome, <strong>{}</strong>!</p>
    
    <div class="token-box">
        <h3>🔑 Your Authentication Token:</h3>
        <p class="token">{}</p>
        <p><small>This token is valid for 5 minutes and is automatically set as a cookie.</small></p>
    </div>
    
    <h3>🔐 Test Protected Pages:</h3>
    <ul>
        <li><a href="/secret">Access Secret Page</a></li>
        <li><a href="/protected/dashboard">Access Protected Dashboard</a></li>
        <li><a href="/protected/admin">Access Admin Panel</a></li>
    </ul>
    
    <p><a href="/logout">🚪 Logout</a></p>
</body>
</html>"#, username, session.token).trim().to_string();

            let mut response = HttpResponse::ok(body.as_bytes(), "text/html");
            
            // Add Set-Cookie header
            response.headers.insert(
                "Set-Cookie".to_string(),
                format!("auth_token={}; Path=/; HttpOnly; Max-Age=300", session.token)
            );
            
            response
        } else {
            println!("❌ Authentication failed for user: '{}' with password length: {}", username, password.len());
            // Login failed
            let body = r#"
<!DOCTYPE html>
<html>
<head><title>Login Failed</title></head>
<body>
    <h1>Login Failed</h1>
    <p>Invalid username or password.</p>
    <p><a href="/login">Try Again</a></p>
</body>
</html>"#.trim();

            let mut response = HttpResponse::error(401, "Unauthorized");
            response.body = body.as_bytes().to_vec();
            response.headers.insert("Content-Length".to_string(), body.len().to_string());
            response
        }
    }

    /// Serve login form
    pub fn serve_login_form() -> HttpResponse {
        let body = r#"
<!DOCTYPE html>
<html>
<head>
    <title>Login</title>
    <style>
        body { font-family: Arial, sans-serif; max-width: 400px; margin: 50px auto; padding: 20px; }
        .form-group { margin-bottom: 15px; }
        label { display: block; margin-bottom: 5px; }
        input[type="text"], input[type="password"] { width: 100%; padding: 8px; border: 1px solid #ddd; }
        button { background-color: #007bff; color: white; padding: 10px 20px; border: none; cursor: pointer; }
        button:hover { background-color: #0056b3; }
    </style>
</head>
<body>
    <h1>Login</h1>
    <form method="POST" action="/login">
        <div class="form-group">
            <label for="username">Username:</label>
            <input type="text" id="username" name="username" required>
        </div>
        <div class="form-group">
            <label for="password">Password:</label>
            <input type="password" id="password" name="password" required>
        </div>
        <button type="submit">Login</button>
    </form>
    <p><small>Use username: <strong>admin</strong>, password: <strong>password123</strong></small></p>
</body>
</html>"#.trim();

        HttpResponse::ok(body.as_bytes(), "text/html")
    }
}
