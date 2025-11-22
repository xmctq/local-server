# Test Cases 


# 1- code status tests using Curl and Netcat
## Prerequisites

1. Start the server: `cargo run --bin server`
2. Ensure the server is running on `127.0.0.1:8080`
3. Make sure you have `netcat` (`nc`) installed for raw HTTP tests

---

## 2xx Success Status Codes

### Test 1: Root Directory Access (200 OK)
```bash
curl -i http://127.0.0.1:8080/
```
**Expected:** 200 OK with index.html content

### Test 2: Direct Index File Access (200 OK)
```bash
curl -i http://127.0.0.1:8080/index.html
```
**Expected:** 200 OK with index.html content

### Test 3: Existing File Access (200 OK)
```bash
# Create a test file first
echo "Test content" > www/test.html
curl -i http://127.0.0.1:8080/test.html
```
**Expected:** 200 OK with file content

### Test 4: Different MIME Types (200 OK)
```bash
# CSS file 
echo "body { color: red; }" > www/style.css
curl -i http://127.0.0.1:8080/style.css

# JavaScript file
echo "console.log('hello');" > www/script.js
curl -i http://127.0.0.1:8080/script.js

# JSON file
echo '{"test": "data"}' > www/data.json
curl -i http://127.0.0.1:8080/data.json
```
**Expected:** 200 OK with appropriate Content-Type headers

### Test 5: POST Method (200 OK)
```bash
curl -i -X POST http://127.0.0.1:8080/
```
**Expected:** 200 OK with index.html content (POST treated like GET for static files)

### Test 6: HEAD Method (200 OK)
```bash
curl -i -X HEAD http://127.0.0.1:8080/
```
**Expected:** 200 OK with headers only (no body)

### Test 7: OPTIONS Method (200 OK)
```bash
curl -i -X OPTIONS http://127.0.0.1:8080/
```
**Expected:** 200 OK with Allow header showing supported methods

---

## 4xx Client Error Status Codes

### Test 8: Malformed HTTP Request (400 Bad Request)
```bash
echo -e "INVALID REQUEST\r\n\r\n" | nc 127.0.0.1 8080
```
**Expected:** 400 Bad Request

### Test 9: Missing HTTP Version (400 Bad Request)
```bash
echo -e "GET /index.html\r\nHost: 127.0.0.1:8080\r\n\r\n" | nc 127.0.0.1 8080
```
**Expected:** 400 Bad Request

### Test 10: Missing Host Header (400 Bad Request)
```bash
echo -e "GET /index.html HTTP/1.1\r\n\r\n" | nc 127.0.0.1 8080
```
**Expected:** 400 Bad Request

### Test 11: Basic Path Traversal (403 Forbidden)
```bash
echo -e "GET /../Cargo.toml HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n" | nc 127.0.0.1 8080
```
**Expected:** 403 Forbidden

### Test 11: Basic Path Traversal (403 Forbidden)
```bash
echo -e "GET /../Cargo.toml HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n" | nc 127.0.0.1 8080
```
**Expected:** 403 Forbidden

### Test 12: Double Path Traversal (403 Forbidden)
```bash
echo -e "GET /../../etc/passwd HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n" | nc 127.0.0.1 8080
```
**Expected:** 403 Forbidden

### Test 13: Path Traversal with File (403 Forbidden)
```bash
echo -e "GET /../config.json HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n" | nc 127.0.0.1 8080
```
**Expected:** 403 Forbidden

### Test 14: Backslash Path Traversal (403 Forbidden)
```bash
echo -e "GET /..\\Cargo.toml HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n" | nc 127.0.0.1 8080
```
**Expected:** 403 Forbidden

### Test 15: Permission Denied File (403 Forbidden)
```bash
# Create a file with no permissions (requires sudo)
sudo touch www/no_permission.txt
sudo chmod 000 www/no_permission.txt
curl -i http://127.0.0.1:8080/no_permission.txt

# Clean up 
sudo rm www/no_permission.txt
```
**Expected:** 403 Forbidden

### Test 16: Filesystem Permission Issue (403 Forbidden)
```bash
# First create a backup of current permissions
ORIGINAL_PERMS=$(stat -c "%a" www)
sudo chmod 000 www
curl -i http://127.0.0.1:8080/index.html

# Restore permissions immediately
sudo chmod $ORIGINAL_PERMS www
```
**Expected:** 403 Forbidden (server detects directory access permission issues)

### Test 17: Non-existent File (404 Not Found)
```bash
curl -i http://127.0.0.1:8080/nonexistent.html
```
**Expected:** 404 Not Found

### Test 18: Non-existent Directory (404 Not Found)
```bash
curl -i http://127.0.0.1:8080/missing/file.html
```
**Expected:** 404 Not Found

### Test 19: File with Wrong Extension (404 Not Found)
```bash
curl -i http://127.0.0.1:8080/index.php
```
**Expected:** 404 Not Found

### Test 20: Case Sensitive Path (404 Not Found)
```bash
curl -i http://127.0.0.1:8080/INDEX.HTML
```
**Expected:** 404 Not Found (assuming case-sensitive filesystem)

### Test 21: Directory Instead of File (404 Not Found)
```bash
# Create a directory with same name as expected file
mkdir -p www/directory_not_file
curl -i http://127.0.0.1:8080/directory_not_file

# Clean up
rmdir www/directory_not_file
```
**Expected:** 404 Not Found (Not a file)

### Test 22: Unsupported Method (405 Method Not Allowed)
```bash
echo -e "PATCH / HTTP/1.1\r\nHost: 127.0.0.1:8080\r\n\r\n" | nc 127.0.0.1 8080
```
**Expected:** 405 Method Not Allowed

### Test 23: Very Long URL Path (414 URI Too Long)
```bash
# Create a path longer than 100 characters
LONG_PATH=$(printf 'a%.0s' {1..150})  # 150 characters, exceeds 100 limit
curl -i "http://127.0.0.1:8080/$LONG_PATH"
```
**Expected:** 414 URI Too Long (path exceeds 100 character limit)

---

## 5xx Server Error Status Codes

### Test 24: Large File That Exhausts Server Resources (500 Internal Server Error)
```bash
# Create a very large file (over 100MB limit)
dd if=/dev/zero of=www/huge_file.txt bs=1M count=150  # 150MB file
curl -i http://127.0.0.1:8080/huge_file.txt

# Clean up
rm www/huge_file.txt
```
**Expected:** 500 Internal Server Error (File too large - server resource protection)

### Test 25: File Metadata Access Error (500 Internal Server Error)
```bash
# Create a file and then manipulate its permissions in a way that metadata access fails
echo "test content" > www/metadata_test.txt
chmod 600 www/metadata_test.txt  # Only owner can read/write
sudo chown root:root www/metadata_test.txt  # Change ownership to root
curl -i http://127.0.0.1:8080/metadata_test.txt

# Clean up (requires sudo)
sudo rm www/metadata_test.txt
```
**Expected:** 500 Internal Server Error (File metadata error) or 403 Forbidden (depending on system)

### Test 26: Root Directory Access Issues (500 Internal Server Error)
```bash
# Stop your server first (Ctrl+C)
# Make the www directory temporarily inaccessible 
sudo chmod 000 www
```
Then in another terminal:
```bash
# Start server
cargo run --bin server

# In another terminal, try to access any file
curl -i http://127.0.0.1:8080/
# Should return: 500 Internal Server Error (Cannot access root directory)

# Restore permissions
sudo chmod 755 www
```

### Test 27: PUT Method (200 OK on Server1, with proper route)
```bash
# PUT is supported on Server1 root path
curl -i -X PUT -d "test content" http://127.0.0.1:8080/
```
**Expected:** 200 OK (PUT method is supported on Server1 root)

### Test 27b: PUT Method for File Upload (Server2)
```bash
# PUT with multipart upload on Server2
curl -i -X PUT -F "file=@testfile.txt" http://127.0.0.1:8083/upload
```
**Expected:** 200 OK with JSON response showing uploaded file

### Test 28: DELETE Method (200 OK with proper route)
```bash
# First upload a file to delete
curl -X POST -F "file=@testfile.txt" http://127.0.0.1:8080/upload

# Then delete it
curl -i -X DELETE http://127.0.0.1:8080/uploads/testfile.txt
```
**Expected:** 200 OK (DELETE method is supported on uploads routes)

---

## Edge Cases

### Test 29 URL with Special Characters
```bash
curl -i "http://127.0.0.1:8080/file%20with%20spaces.html"
```
**Expected:** 404 Not Found (unless file exists)

### Test 30: Empty Path After Domain
```bash
curl -i http://127.0.0.1:8080
```
**Expected:** 200 OK (should serve index.html)

### Test 31: Corrupted File System Entry
```bash
# This test simulates filesystem corruption (be very careful)
# Create a file and then create a scenario where it exists but can't be read
echo "test content" > www/corrupt_test.txt
# On some systems, you can simulate this by changing file permissions after creation
chmod 000 www/corrupt_test.txt
curl -i http://127.0.0.1:8080/corrupt_test.txt

# Clean up
chmod 644 www/corrupt_test.txt
rm www/corrupt_test.txt
```
**Expected:** 403 Forbidden (File permission denied)

# Cookies test using Curl

# 1. Test homepage
curl -i http://127.0.0.1:8080/

# 2. Try to access protected route (should get 401)
curl -i http://127.0.0.1:8080/secret

# 3. Get login form
curl -i http://127.0.0.1:8080/login

# 4. Login with credentials
curl -i -X POST -d "username=admin&password=password123" \
  -H "Content-Type: application/x-www-form-urlencoded" \
  http://127.0.0.1:8080/login

# 5. Access protected route with cookie (extract token from step 4)
curl -i -H "Cookie: auth_token=YOUR_TOKEN_HERE" \
  http://127.0.0.1:8080/secret

---

# 2- Server2 Specific Tests (Ports 8082, 8083, 8084)

## Upload Tests

### Test S2-1: GET Upload Page
```bash
curl -i http://127.0.0.1:8083/upload.html
```
**Expected:** 200 OK with upload.html page

### Test S2-2: POST File Upload
```bash
echo "Test file content" > testfile.txt
curl -i -X POST -F "file=@testfile.txt" http://127.0.0.1:8083/upload
```
**Expected:** 200 OK with JSON response `{"success": true, ...}`

### Test S2-3: PUT File Upload (Server2 Exclusive)
```bash
echo "PUT test content" > putfile.txt
curl -i -X PUT -F "file=@putfile.txt" http://127.0.0.1:8083/upload
```
**Expected:** 200 OK with JSON response `{"success": true, ...}`

### Test S2-4: GET Uploaded Files
```bash
curl -i http://127.0.0.1:8083/uploads/testfile.txt
```
**Expected:** 200 OK with file content

### Test S2-5: DELETE Uploaded File
```bash
curl -i -X DELETE http://127.0.0.1:8083/uploads/testfile.txt
```
**Expected:** 200 OK - File deleted

### Test S2-6: Upload Without Trailing Slash
```bash
echo "No slash test" > noslash.txt
curl -i -X POST -F "file=@noslash.txt" http://127.0.0.1:8083/upload
```
**Expected:** 200 OK (route handles both /upload and /upload/)

### Test S2-7: Re-upload Same File After Delete
```bash
# Upload file
echo "Original content" > reupload.txt
curl -i -X POST -F "file=@reupload.txt" http://127.0.0.1:8083/upload

# Delete file
curl -i -X DELETE http://127.0.0.1:8083/uploads/reupload.txt

# Re-upload same file
curl -i -X POST -F "file=@reupload.txt" http://127.0.0.1:8083/upload
```
**Expected:** All operations succeed (200 OK) - file should exist after re-upload

## Method Restriction Tests

### Test S2-8: Invalid Method on Upload Page
```bash
curl -i -X POST http://127.0.0.1:8083/upload.html
```
**Expected:** 405 Method Not Allowed

### Test S2-9: Invalid Method on Upload Endpoint
```bash
curl -i -X GET http://127.0.0.1:8083/upload
```
**Expected:** 405 Method Not Allowed

### Test S2-10: DELETE on Upload Endpoint
```bash
curl -i -X DELETE http://127.0.0.1:8083/upload
```
**Expected:** 405 Method Not Allowed

## Body Size Limit Tests (Server2: 2MB limit)

### Test S2-11: Upload Within Size Limit
```bash
# Create a 1MB file
dd if=/dev/zero of=small.bin bs=1M count=1
curl -i -X POST -F "file=@small.bin" http://127.0.0.1:8083/upload
rm small.bin
```
**Expected:** 200 OK

### Test S2-12: Upload Exceeding Size Limit
```bash
# Create a 3MB file (exceeds 2MB limit)
dd if=/dev/zero of=large.bin bs=1M count=3
curl -i -X POST -F "file=@large.bin" http://127.0.0.1:8083/upload
rm large.bin
```
**Expected:** 413 Payload Too Large

## Virtual Hosting Tests (Port 8082 Shared)

### Test S2-13: Access Server2 on Shared Port with Host Header
```bash
curl -i -H "Host: server2" http://127.0.0.1:8082/
```
**Expected:** 200 OK with Server2 index.html

### Test S2-14: Upload to Server2 via Shared Port
```bash
echo "Shared port upload" > shared.txt
curl -i -X POST -F "file=@shared.txt" -H "Host: server2" http://127.0.0.1:8082/upload
```
**Expected:** 200 OK with JSON response

### Test S2-15: Files Directory Access
```bash
curl -i http://127.0.0.1:8083/files
```
**Expected:** 404 Not Found or directory listing (depending on content)

### Test S2-16: Files Directory DELETE
```bash
# First create a file in files directory
echo "File to delete" > www/server2/files/deleteme.txt
curl -i -X DELETE http://127.0.0.1:8083/files/deleteme.txt
```
**Expected:** 200 OK - File deleted

# 6. Test protected dashboard
curl -i -H "Cookie: auth_token=YOUR_TOKEN_HERE" \
  http://127.0.0.1:8080/protected/dashboard

# 7. Test logout functionality
curl -i -H "Cookie: auth_token=YOUR_TOKEN_HERE" \
  http://127.0.0.1:8080/logout

# 8. Try to access protected route after logout (should get 401)
curl -i -H "Cookie: auth_token=YOUR_TOKEN_HERE" \
  http://127.0.0.1:8080/secret