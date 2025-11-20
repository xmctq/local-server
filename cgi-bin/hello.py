#!/usr/bin/env python3
# -*- coding: utf-8 -*-

import os
import sys
import io
import json
import urllib.parse
from datetime import datetime

# Ensure stdout uses UTF-8 encoding on Windows
sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding='utf-8')

def main():
    # CGI headers - required
    print("Content-Type: text/html")
    print()  # Empty line required after headers

    # HTML response
    print("""<!DOCTYPE html>
            <html>
            <head>
                <title>CGI Test - Hello World</title>
                <style>
                    body {{ font-family: Arial, sans-serif; margin: 40px; }}
                    .section {{ background: #f5f5f5; padding: 15px; margin: 10px 0; border-radius: 5px; }}
                    .env-var {{ background: #e8f4fd; padding: 5px; margin: 2px 0; }}
                    .data {{ background: #fff2e8; padding: 10px; margin: 5px 0; }}
                </style>
            </head>
            <body>
                <h1>=
            CGI Script Test - Success!</h1>
                <div class="section">
                    <h2>Basic Information</h2>
                    <p><strong>Timestamp:</strong> {}</p>
                    <p><strong>Python Version:</strong> {}</p>
                    <p><strong>Script Path:</strong> {}</p>
                </div>

                <div class="section">
                    <h2>Request Method & Data</h2>
                    <p><strong>Request Method:</strong> {}</p>
                    <p><strong>Query String:</strong> {}</p>
                    <p><strong>Content Type:</strong> {}</p>
                    <p><strong>Content Length:</strong> {}</p>
                </div>
""".format(
        datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
        sys.version,
        os.environ.get('SCRIPT_NAME', 'Unknown'), # set SCRIPT_NAME if available, if not, show Unknown
        os.environ.get('REQUEST_METHOD', 'Unknown'),
        os.environ.get('QUERY_STRING', 'None'),
        os.environ.get('CONTENT_TYPE', 'None'),
        os.environ.get('CONTENT_LENGTH', '0')
    ))

    # Show POST data if present
    if os.environ.get('REQUEST_METHOD') == 'POST':
        content_length = int(os.environ.get('CONTENT_LENGTH', 0))
        if content_length > 0:
            post_data = sys.stdin.read(content_length)
            content_type = os.environ.get('CONTENT_TYPE', '')

            print(f'''
            <div class="data">
                <h3>POST Data Received:</h3>
                <p><strong>Raw Data:</strong> {post_data}</p>
                <p><strong>Length:</strong> {len(post_data)} bytes</p>
            </div>''')

            # Parse form data if it's URL-encoded
            if content_type == 'application/x-www-form-urlencoded':
                try:
                    parsed_data = urllib.parse.parse_qs(post_data)
                    print('''
                        <div class="data">
                            <h3>Parsed Form Parameters:</h3>''')
                    for key, values in parsed_data.items():
                        # parse_qs returns lists, so take the first value
                        value = values[0] if values else ''
                        print(f'        <p><strong>{key}:</strong> {value}</p>')
                    print('    </div>')
                except Exception as e:
                    print(f'''
                        <div class="data">
                            <h3>Form Parsing Error:</h3>
                            <p style="color: red;">{e}</p>
                        </div>''')
            elif content_type.startswith('application/json'):
                try:
                    json_data = json.loads(post_data)
                    print('''
                        <div class="data">
                            <h3>Parsed JSON Data:</h3>''')
                    for key, value in json_data.items():
                        print(f'        <p><strong>{key}:</strong> {value}</p>')
                    print('    </div>')
                except Exception as e:
                    print(f'''
                        <div class="data">
                            <h3>JSON Parsing Error:</h3>
                            <p style="color: red;">{e}</p>
                        </div>''')

    # Show important environment variables
    print("""
        <div class="section">
            <h2>CGI Environment Variables</h2>""")

    important_vars = [
        'REQUEST_METHOD', 'QUERY_STRING', 'CONTENT_TYPE', 'CONTENT_LENGTH',
        'HTTP_HOST', 'HTTP_USER_AGENT', 'SERVER_NAME', 'SERVER_PORT',
        'SCRIPT_NAME', 'PATH_INFO', 'REMOTE_ADDR'
    ]

    for var in important_vars:
        value = os.environ.get(var, 'Not Set')
        print(f'        <div class="env-var"><strong>{var}:</strong> {value}</div>')

    print("""
        </div>

        <div class="section">
            <h2>Test Status</h2>
            <p style="color: green; font-weight: bold;"> CGI Script Executed Successfully!</p>
            <p>This confirms your HTTP server's CGI implementation is working.</p>
        </div>

    </body>
    </html>""")

if __name__ == "__main__":
    main()