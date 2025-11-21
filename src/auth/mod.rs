use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH, Instant, Duration};
use std::fs;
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
    pub username: String,
    #[allow(dead_code)]
    pub created_at: u64,
    pub expires_at: u64,
}

impl Session {
    pub fn is_expired(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("Time went backwards")
            .as_secs();
        
        now > self.expires_at
    }
}

/// Authentication manager - handles session validation only
/// Login/logout operations are handled by CGI scripts (nginx-style)
/// Uses in-memory cache with periodic file sync for optimal performance
pub struct AuthManager {
    sessions: HashMap<String, Session>,
    last_file_check: Instant,  // Track when we last reloaded from file
}

impl AuthManager {
    pub fn new() -> Self {
        AuthManager {
            sessions: HashMap::new(),
            last_file_check: Instant::now(),
        }
    }

    /// Check if request is authorized and handle expired sessions
    /// Load sessions from sessions.json file (created by CGI login script)
    fn load_sessions_from_file(&mut self) {
        // Clear existing sessions first (to sync with file state)
        self.sessions.clear();
        
        if let Ok(content) = fs::read_to_string("sessions.json") {
            if let Ok(json_sessions) = serde_json::from_str::<HashMap<String, serde_json::Value>>(&content) {
                for (session_id, session_data) in json_sessions {
                    if let (Some(username), Some(created_at)) = (
                        session_data.get("username").and_then(|v| v.as_str()),
                        session_data.get("created_at").and_then(|v| v.as_f64())
                    ) {
                        // Session expires after 1 hour (3600 seconds)
                        let expires_at = created_at as u64 + 3600;
                        self.sessions.insert(session_id, Session {
                            username: username.to_string(),
                            created_at: created_at as u64,
                            expires_at,
                        });
                    }
                }
            }
        }
    }

    pub fn check_authorization(&mut self, request: &HttpRequest) -> AuthResult {
        let now = Instant::now();
        
        // Only reload from file every 1 second (Nginx-style caching)
        // This prevents disk I/O on every request while keeping logout responsive
        if now.duration_since(self.last_file_check) > Duration::from_secs(1) {
            self.load_sessions_from_file();
            self.last_file_check = now;
        }
        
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

    /// Handle expired session - return simple unauthorized response with cleared cookie
    /// The actual expired session page should be served as a static HTML file
    pub fn handle_expired_session(&self, _username: &str) -> HttpResponse {
        let mut response = HttpResponse::error(401, "Unauthorized - Session Expired");
        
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
}
