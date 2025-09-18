#!/usr/bin/env python3

import os
import sys

def main():
    # CGI headers
    print("Content-Type: text/plain")
    print()

    print("=== Chunked Encoding Test ===")
    print(f"Request Method: {os.environ.get('REQUEST_METHOD', 'Unknown')}")
    print(f"Content-Length: {os.environ.get('CONTENT_LENGTH', 'Not Set')}")
    print(f"Transfer-Encoding: {os.environ.get('HTTP_TRANSFER_ENCODING', 'Not Set')}")
    print(f"Content-Type: {os.environ.get('CONTENT_TYPE', 'Not Set')}")
    print()

    # Read all input data
    if os.environ.get('REQUEST_METHOD') == 'POST':
        print("=== Reading POST Data ===")

        content_length = os.environ.get('CONTENT_LENGTH')
        if content_length:
            # Unchunked - read exact length
            data = sys.stdin.read(int(content_length))
            print(f"Read {len(data)} bytes (Content-Length specified)")
            print(f"Data: {repr(data)}")
        else:
            # Potentially chunked - read until EOF
            data = sys.stdin.read()
            print(f"Read {len(data)} bytes (no Content-Length, potential chunked)")
            print(f"Data: {repr(data)}")

    print()
    print("=== Test Complete ===")

if __name__ == "__main__":
    main()