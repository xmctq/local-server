#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Logout CGI Script
Handles user logout by clearing the session cookie
"""

import os
import sys
import io

# Ensure stdout uses UTF-8 encoding on Windows
sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding='utf-8')

# Get the cookie from the request
cookie_header = os.environ.get('HTTP_COOKIE', '')

# Create Set-Cookie header to clear the session
# Set expiration date in the past to delete the cookie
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
    <p>You have been logged out. Redirecting...</p>
</body>
</html>""")
