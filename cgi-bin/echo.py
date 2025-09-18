#!/usr/bin/env python3

import os
import sys

def main():
    # CGI headers
    print("Content-Type: application/json")
    print()

    # Get request details
    method = os.environ.get('REQUEST_METHOD', 'Unknown')
    content_length = int(os.environ.get('CONTENT_LENGTH', 0))
    content_type = os.environ.get('CONTENT_TYPE', 'None')
    query_string = os.environ.get('QUERY_STRING', '')

    # Read POST data if present
    post_data = ""
    if method == 'POST' and content_length > 0:
        post_data = sys.stdin.read(content_length)

    # Return JSON response
    response = {
        "status": "success",
        "method": method,
        "content_type": content_type,
        "content_length": content_length,
        "query_string": query_string,
        "post_data": post_data,
        "data_received_bytes": len(post_data),
        "message": "CGI Echo Script - Data received successfully"
    }

    import json
    print(json.dumps(response, indent=2))

if __name__ == "__main__":
    main()