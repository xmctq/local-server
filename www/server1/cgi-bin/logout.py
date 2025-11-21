#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Logout CGI Script
Handles user logout by clearing the session cookie AND deleting server-side session
Nginx-style: Both client-side and server-side logout
"""

import os
import sys
import io
import json

# Ensure stdout uses UTF-8 encoding on Windows
sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding='utf-8')

SESSIONS_FILE = 'sessions.json'

def load_sessions():
    """Load sessions from file"""
    try:
        abs_path = os.path.abspath(SESSIONS_FILE)
        if os.path.exists(abs_path):
            with open(abs_path, 'r') as f:
                return json.load(f)
    except Exception as e:
        # Log to stderr for debugging
        print(f"ERROR loading sessions: {e}, CWD: {os.getcwd()}, Path: {os.path.abspath(SESSIONS_FILE)}", file=sys.stderr)
    return {}

def save_sessions(sessions):
    """Save sessions to file"""
    try:
        abs_path = os.path.abspath(SESSIONS_FILE)
        with open(abs_path, 'w') as f:
            json.dump(sessions, f, indent=2)
        print(f"DEBUG: Saved {len(sessions)} sessions to {abs_path}", file=sys.stderr)
    except Exception as e:
        print(f"ERROR saving sessions: {e}, CWD: {os.getcwd()}, Path: {os.path.abspath(SESSIONS_FILE)}", file=sys.stderr)

def delete_session(session_id):
    """Delete session from storage (Nginx-style logout)"""
    sessions = load_sessions()
    if session_id in sessions:
        del sessions[session_id]
        save_sessions(sessions)
        return True
    return False

# Get the cookie from the request
cookie_header = os.environ.get('HTTP_COOKIE', '')

# Extract session ID from cookie
session_id = None
if cookie_header:
    cookies = {}
    for cookie in cookie_header.split(';'):
        if '=' in cookie:
            name, value = cookie.strip().split('=', 1)
            cookies[name] = value
    session_id = cookies.get('auth_token')

# Delete session from server-side storage (like Redis in production)
if session_id:
    print(f"DEBUG: Attempting to delete session_id: {session_id}, CWD: {os.getcwd()}", file=sys.stderr)
    result = delete_session(session_id)
    print(f"DEBUG: Delete result: {result}", file=sys.stderr)
else:
    print(f"DEBUG: No session_id found in cookies. Cookie header: {cookie_header}", file=sys.stderr)

# Clear client-side cookie
print("Content-Type: text/html")
print("Set-Cookie: auth_token=; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT; HttpOnly")
print("Location: /")
print()  # Empty line to end headers

# Optional: HTML response body (won't be shown due to redirect)
print("""<!DOCTYPE html>
<html>
<head>
    <meta http-equiv="refresh" content="0;url=/">
    <title>Logged Out</title>
</head>
<body>
    <p>You have been logged out. Session invalidated on server. Redirecting...</p>
</body>
</html>""")
