#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Login CGI Script
Handles user authentication and session creation
"""

import os
import sys
import io

# Ensure stdout uses UTF-8 encoding on Windows
sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding='utf-8')
import urllib.parse
import uuid
import time
import json

# Simple in-memory session storage (in production, use Redis/database)
# Format: {session_id: {'username': 'admin', 'created_at': timestamp}}
SESSIONS_FILE = 'sessions.json'

def load_sessions():
    """Load sessions from file"""
    try:
        if os.path.exists(SESSIONS_FILE):
            with open(SESSIONS_FILE, 'r') as f:
                return json.load(f)
    except:
        pass
    return {}

def save_sessions(sessions):
    """Save sessions to file"""
    try:
        with open(SESSIONS_FILE, 'w') as f:
            json.dump(sessions, f)
    except:
        pass

def create_session(username):
    """Create a new session and return session_id"""
    session_id = str(uuid.uuid4())
    sessions = load_sessions()
    sessions[session_id] = {
        'username': username,
        'created_at': time.time()
    }
    save_sessions(sessions)
    return session_id

def authenticate(username, password):
    """Check if credentials are valid"""
    # Simple hardcoded credentials (in production, use database)
    valid_users = {
        'admin': 'admin',
        'user': 'password'
    }
    return valid_users.get(username) == password

# Read POST data
content_length = int(os.environ.get('CONTENT_LENGTH', 0))
if content_length > 0:
    post_data = sys.stdin.read(content_length)
    params = urllib.parse.parse_qs(post_data)
    
    username = params.get('username', [''])[0]
    password = params.get('password', [''])[0]
    
    if authenticate(username, password):
        # Create session
        session_id = create_session(username)
        
        # Return success with session cookie
        print("Content-Type: text/html")
        print(f"Set-Cookie: auth_token={session_id}; Path=/; HttpOnly; Max-Age=3600")
        print("Location: /secret")
        print()  # Empty line to end headers
        
        print(f"""<!DOCTYPE html>
<html>
<head>
    <meta http-equiv="refresh" content="0;url=/secret">
    <title>Login Successful</title>
</head>
<body>
    <p>Login successful! Redirecting...</p>
</body>
</html>""")
    else:
        # Invalid credentials
        print("Content-Type: text/html")
        print()
        
        print("""<!DOCTYPE html>
<html>
<head>
    <title>Login Failed</title>
    <style>
        body { font-family: Arial, sans-serif; max-width: 400px; margin: 50px auto; padding: 20px; }
        .error { color: red; padding: 10px; background: #fee; border: 1px solid red; margin-bottom: 20px; }
    </style>
</head>
<body>
    <div class="error">
        <strong>Login Failed!</strong><br>
        Invalid username or password.
    </div>
    <a href="/login">&larr; Back to Login</a>
</body>
</html>""")
else:
    # No POST data - redirect to login form
    print("Content-Type: text/html")
    print("Location: /login")
    print()
