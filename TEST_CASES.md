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

### Test 27: PUT Method (501 Not Implemented)
```bash
curl -i -X PUT http://127.0.0.1:8080/
```
**Expected:** 501 Not Implemented (PUT method not yet implemented)

### Test 28 DELETE Method (501 Not Implemented)
```bash
curl -i -X DELETE http://127.0.0.1:8080/
```
**Expected:** 501 Not Implemented (DELETE method not yet implemented)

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

# 6. Test protected dashboard
curl -i -H "Cookie: auth_token=YOUR_TOKEN_HERE" \
  http://127.0.0.1:8080/protected/dashboard

# 7. Test logout functionality
curl -i -H "Cookie: auth_token=YOUR_TOKEN_HERE" \
  http://127.0.0.1:8080/logout

# 8. Try to access protected route after logout (should get 401)
curl -i -H "Cookie: auth_token=YOUR_TOKEN_HERE" \
  http://127.0.0.1:8080/secret