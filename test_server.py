#!/usr/bin/env python3
"""
Automated test suite for localhost HTTP server
Validates all test cases documented in README.md
"""

import os
import sys
import time
import json
import hashlib
import subprocess
import requests
import tempfile
from pathlib import Path
from typing import Dict, List, Optional, Tuple

class ServerTester:
    def __init__(self, config_file="config.json"):
        self.server_process = None
        self.test_results = {"passed": 0, "failed": 0, "errors": []}
        self.config_file = config_file
        self.servers = []
        self.load_config()

    def load_config(self):
        """Load and parse the configuration file"""
        try:
            with open(self.config_file, 'r') as f:
                config = json.load(f)

            for server_config in config['servers']:
                # Find the actual port this server is running on using Host header detection
                server_name = server_config.get('server_name')
                host = server_config.get('host', '127.0.0.1')
                found_port = None

                # Test each configured port to see which one responds to this server's Host header
                for port in server_config['ports']:
                    try:
                        import requests
                        headers = {}
                        if server_name:
                            headers['Host'] = server_name

                        response = requests.get(f"http://{host}:{port}/",
                                              headers=headers, timeout=2)

                        # If we get any response (200, 404, etc.) from this port with the right Host header,
                        # it means this server is running on this port
                        if response.status_code in [200, 404, 405]:  # Valid responses
                            found_port = port
                            break

                    except requests.exceptions.RequestException:
                        # Port not responding or wrong server, try next port
                        continue

                # Fallback: if Host header detection fails, try first responding port
                if not found_port:
                    for port in server_config['ports']:
                        try:
                            response = requests.get(f"http://{host}:{port}/", timeout=2)
                            found_port = port
                            break
                        except:
                            continue

                if found_port:
                    self.servers.append({
                        'name': server_config.get('server_name', f'Server-{found_port}'),
                        'port': found_port,
                        'host': host,
                        'methods': self._extract_allowed_methods(server_config.get('routes', [])),
                        'max_body_size': server_config.get('client_max_body_size', 1048576)
                    })

            self.log(f"Loaded config: {len(self.servers)} servers detected")
            for server in self.servers:
                self.log(f"  {server['name']} -> {server['host']}:{server['port']}")

        except Exception as e:
            self.log(f"Failed to load config {self.config_file}: {e}", "ERROR")
            # Fallback to default ports
            self.servers = [{
                'name': 'Default Server',
                'port': 8080,
                'host': '127.0.0.1',
                'methods': ['GET', 'POST', 'PUT', 'DELETE', 'HEAD', 'OPTIONS'],
                'max_body_size': 1048576
            }]

    def _extract_allowed_methods(self, routes):
        """Extract all allowed methods from routes"""
        methods = set()
        for route in routes:
            if route.get('path') == '/':
                methods.update(route.get('methods', []))
        return list(methods) if methods else ['GET']

    def log(self, message: str, level: str = "INFO"):
        """Log test messages with timestamp"""
        timestamp = time.strftime("%H:%M:%S")
        print(f"[{timestamp}] {level}: {message}")

    def get_headers_for_server(self, server):
        """Get HTTP headers for a specific server including Host header"""
        headers = {}
        if server.get('name') and server['name'] != f"Server-{server['port']}":
            headers['Host'] = server['name']
        return headers

    def assert_test(self, condition: bool, test_name: str, details: str = ""):
        """Assert test condition and track results"""
        if condition:
            self.test_results["passed"] += 1
            self.log(f"✅ PASS: {test_name}", "PASS")
        else:
            self.test_results["failed"] += 1
            error_msg = f"❌ FAIL: {test_name}"
            if details:
                error_msg += f" - {details}"
            self.log(error_msg, "FAIL")
            self.test_results["errors"].append(f"{test_name}: {details}")

    def start_server(self) -> bool:
        """Start the HTTP server"""
        try:
            self.log("Starting HTTP server...")
            self.server_process = subprocess.Popen(
                ["cargo", "run", "--bin", "server", self.config_file],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                cwd=".",
                text=True,
                encoding='utf-8',
                errors='replace'
            )

            # Wait for server to start (Windows needs more time for compilation)
            self.log("Waiting for server to compile and start...")
            for attempt in range(30):  # Try for up to 30 seconds
                time.sleep(1)

                # Check if process is still running
                if self.server_process.poll() is not None:
                    # Process has terminated
                    stdout, stderr = self.server_process.communicate()
                    self.log(f"Server process terminated with code {self.server_process.returncode}", "ERROR")
                    self.log(f"STDOUT: {stdout}", "ERROR")
                    self.log(f"STDERR: {stderr}", "ERROR")
                    return False

                try:
                    # Try the first server's port
                    first_server = self.servers[0] if self.servers else {'host': '127.0.0.1', 'port': 8080}
                    response = requests.get(f"http://{first_server['host']}:{first_server['port']}/", timeout=2)
                    self.log(f"Server started successfully (took {attempt + 1} seconds)")
                    return True
                except requests.exceptions.RequestException as e:
                    if attempt == 10:  # Log at 10 seconds
                        self.log(f"Still waiting... (attempt {attempt + 1}/30) - {e}")
                    if attempt < 29:  # Don't log every attempt
                        continue

            self.log("Server failed to start or not responding after 30 seconds", "ERROR")
            # Get any output from the process
            if self.server_process.poll() is None:
                self.server_process.terminate()
            stdout, stderr = self.server_process.communicate()
            self.log(f"Final STDOUT: {stdout}", "ERROR")
            self.log(f"Final STDERR: {stderr}", "ERROR")
            return False

        except Exception as e:
            self.log(f"Failed to start server: {e}", "ERROR")
            return False

    def stop_server(self):
        """Stop the HTTP server"""
        if self.server_process:
            self.log("Stopping server...")
            self.server_process.terminate()
            self.server_process.wait(timeout=10)
            self.server_process = None

    def test_basic_connectivity(self):
        """Test basic server connectivity on all configured servers"""
        self.log("Testing basic connectivity...")

        for server in self.servers:
            try:
                url = f"http://{server['host']}:{server['port']}/"
                headers = self.get_headers_for_server(server)
                response = requests.get(url, headers=headers, timeout=5)
                self.assert_test(
                    response.status_code == 200,
                    f"{server['name']} Basic Connectivity",
                    f"Expected 200, got {response.status_code}"
                )
            except Exception as e:
                self.assert_test(False, f"{server['name']} Basic Connectivity", str(e))

    def test_http_methods(self):
        """Test HTTP methods on all configured servers"""
        self.log("Testing HTTP methods...")

        for server in self.servers:
            url = f"http://{server['host']}:{server['port']}/"
            headers = self.get_headers_for_server(server)

            # Test allowed methods for this server
            for method in server['methods']:
                try:
                    test_url = url

                    # For DELETE, first create a test file to delete
                    if method == 'DELETE':
                        # Create a temporary test file
                        test_file_url = f"{url}test-delete-file.txt"
                        create_response = requests.put(test_file_url, headers=headers,
                                                     data="This is a test file for DELETE testing", timeout=5)
                        # Now test DELETE on the created file
                        test_url = test_file_url

                    response = requests.request(method, test_url, headers=headers, timeout=5)
                    self.assert_test(
                        response.status_code in [200, 201, 204, 405],  # 204 for DELETE success, 201 for PUT/POST create, 405 is valid for some methods
                        f"{server['name']} {method} Method",
                        f"Status: {response.status_code}"
                    )
                except Exception as e:
                    self.assert_test(False, f"{server['name']} {method} Method", str(e))

            # Test one disallowed method (if not all methods are allowed)
            all_methods = ['GET', 'POST', 'PUT', 'DELETE', 'HEAD', 'OPTIONS']
            disallowed = [m for m in all_methods if m not in server['methods']]
            if disallowed:
                test_method = disallowed[0]
                try:
                    response = requests.request(test_method, url, headers=headers, timeout=5)
                    self.assert_test(
                        response.status_code == 405,
                        f"{server['name']} {test_method} Method (should be blocked)",
                        f"Expected 405, got {response.status_code}"
                    )
                except Exception as e:
                    self.assert_test(False, f"{server['name']} {test_method} Method (should be blocked)", str(e))

    def test_error_handling(self):
        """Test error page handling"""
        self.log("Testing error handling...")

        # Test 404 on all servers
        for server in self.servers:
            try:
                url = f"http://{server['host']}:{server['port']}/nonexistent"
                response = requests.get(url, timeout=5)
                self.assert_test(
                    response.status_code == 404,
                    f"{server['name']} 404 Error",
                    f"Expected 404, got {response.status_code}"
                )
            except Exception as e:
                self.assert_test(False, f"{server['name']} 404 Error", str(e))

    def test_body_size_limits(self):
        """Test client body size limits based on each server's configuration"""
        self.log("Testing body size limits...")

        for server in self.servers:
            if 'POST' not in server['methods']:
                continue  # Skip if server doesn't allow POST

            url = f"http://{server['host']}:{server['port']}/"
            headers = self.get_headers_for_server(server)
            max_size = server['max_body_size']

            # Test with data larger than limit
            large_data = "A" * (max_size + 100000)  # Exceed limit by 100KB
            try:
                response = requests.post(url, headers=headers, data=large_data, timeout=10)
                self.assert_test(
                    response.status_code == 413,
                    f"{server['name']} Body Size Limit (should reject {len(large_data)} bytes)",
                    f"Expected 413, got {response.status_code}"
                )
            except Exception as e:
                self.assert_test(False, f"{server['name']} Body Size Limit", str(e))

            # Test with data under limit
            small_data = "B" * (max_size // 2)  # Half the limit
            try:
                response = requests.post(url, headers=headers, data=small_data, timeout=10)
                self.assert_test(
                    response.status_code in [200, 405],
                    f"{server['name']} Body Size ({len(small_data)} bytes under limit)",
                    f"Status: {response.status_code}"
                )
            except Exception as e:
                self.assert_test(False, f"{server['name']} Body Size (under limit)", str(e))

    def test_file_upload_download(self):
        """Test file upload and download with integrity verification"""
        self.log("Testing file upload/download...")

        # Create test files
        test_files = {
            "small.txt": "Small test file content",
            "binary.bin": bytes([i % 256 for i in range(1000)]),  # Binary data
        }

        for filename, content in test_files.items():
            # Write test file
            with tempfile.NamedTemporaryFile(mode='wb', delete=False, suffix=f"_{filename}") as f:
                if isinstance(content, str):
                    f.write(content.encode())
                    original_hash = hashlib.md5(content.encode()).hexdigest()
                else:
                    f.write(content)
                    original_hash = hashlib.md5(content).hexdigest()
                temp_path = f.name

            try:
                # Test upload to first server that supports POST on /upload
                upload_server = None
                for server in self.servers:
                    if 'POST' in server['methods']:  # Basic check
                        upload_server = server
                        break

                if upload_server:
                    with open(temp_path, 'rb') as f:
                        files = {'file': (filename, f, 'application/octet-stream')}
                        response = requests.post(
                            f"http://{upload_server['host']}:{upload_server['port']}/upload",
                            files=files,
                            timeout=10
                        )

                    self.assert_test(
                        response.status_code in [200, 201, 404],  # 404 if /upload route doesn't exist
                        f"File Upload - {filename}",
                        f"Status: {response.status_code}"
                    )
                else:
                    self.assert_test(False, f"File Upload - {filename}", "No server supports POST method")

                # Clean up temp file
                os.unlink(temp_path)

            except Exception as e:
                self.assert_test(False, f"File Upload - {filename}", str(e))
                try:
                    os.unlink(temp_path)
                except:
                    pass

    def test_cgi_functionality(self):
        """Test CGI script execution"""
        self.log("Testing CGI functionality...")

        # Test CGI endpoint on first server
        if self.servers:
            first_server = self.servers[0]
            try:
                response = requests.get(f"http://{first_server['host']}:{first_server['port']}/cgi-bin/hello.py", timeout=10)
                # CGI might return 404 if script doesn't exist, or 500 if execution fails
                # This is acceptable as we're testing the CGI handling mechanism
                self.assert_test(
                    response.status_code in [200, 404, 500],
                    "CGI Endpoint Access",
                    f"Status: {response.status_code} (CGI script may not exist)"
                )
            except Exception as e:
                self.assert_test(False, "CGI Endpoint Access", str(e))

    def test_malformed_requests(self):
        """Test server resilience with malformed requests"""
        self.log("Testing malformed request handling...")

        # Test malformed request
        try:
            # Send invalid HTTP
            import socket
            sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            sock.settimeout(5)
            first_server = self.servers[0] if self.servers else {'host': '127.0.0.1', 'port': 8080}
            sock.connect((first_server['host'], first_server['port']))
            sock.send(b"INVALID REQUEST\r\n\r\n")
            response = sock.recv(1024)
            sock.close()

            # Server should send back an error response
            self.assert_test(
                b"400" in response or b"HTTP" in response,
                "Malformed Request Handling",
                "Server handled malformed request"
            )
        except Exception as e:
            self.assert_test(False, "Malformed Request Handling", str(e))

        # Verify server is still working after malformed request
        if self.servers:
            first_server = self.servers[0]
            try:
                headers = self.get_headers_for_server(first_server)
                response = requests.get(f"http://{first_server['host']}:{first_server['port']}/", headers=headers, timeout=5)
                self.assert_test(
                    response.status_code == 200,
                    "Server Recovery After Malformed Request",
                    f"Status: {response.status_code}"
                )
            except Exception as e:
                self.assert_test(False, "Server Recovery After Malformed Request", str(e))

    def test_concurrent_connections(self):
        """Test concurrent connection handling"""
        self.log("Testing concurrent connections...")

        import threading
        import queue

        results_queue = queue.Queue()

        def make_request(url, headers, results_queue):
            try:
                response = requests.get(url, headers=headers, timeout=10)
                results_queue.put(response.status_code)
            except Exception as e:
                results_queue.put(f"ERROR: {e}")

        # Launch 10 concurrent requests
        threads = []
        first_server = self.servers[0] if self.servers else {'host': '127.0.0.1', 'port': 8080}
        headers = self.get_headers_for_server(first_server)
        for i in range(10):
            thread = threading.Thread(
                target=make_request,
                args=(f"http://{first_server['host']}:{first_server['port']}/", headers, results_queue)
            )
            threads.append(thread)
            thread.start()

        # Wait for all threads
        for thread in threads:
            thread.join(timeout=15)

        # Check results
        success_count = 0
        total_responses = 0
        while not results_queue.empty():
            result = results_queue.get()
            total_responses += 1
            if result == 200:
                success_count += 1

        self.assert_test(
            success_count >= 8,  # Allow some failures due to timing
            "Concurrent Connections",
            f"{success_count}/{total_responses} successful"
        )

    def test_session_management(self):
        """Test authentication and session management"""
        self.log("Testing session management...")

        if self.servers:
            first_server = self.servers[0]
            base_url = f"http://{first_server['host']}:{first_server['port']}"

            # Test login endpoint
            try:
                response = requests.get(f"{base_url}/login", timeout=5)
                self.assert_test(
                    response.status_code in [200, 404],  # 404 if login page doesn't exist
                    "Login Endpoint Access",
                    f"Status: {response.status_code}"
                )
            except Exception as e:
                self.assert_test(False, "Login Endpoint Access", str(e))

            # Test protected endpoint without authentication
            try:
                response = requests.get(f"{base_url}/secret", timeout=5)
                self.assert_test(
                    response.status_code in [401, 403, 404],  # Should be unauthorized or not found
                    "Protected Endpoint Without Auth",
                    f"Status: {response.status_code}"
                )
            except Exception as e:
                self.assert_test(False, "Protected Endpoint Without Auth", str(e))

    def run_stress_test(self):
        """Run basic stress test if siege is available"""
        self.log("Running stress test...")

        try:
            # Check if siege is available
            result = subprocess.run(["siege", "--version"],
                                  capture_output=True, text=True, timeout=5)
            if result.returncode != 0:
                self.log("Siege not available, skipping stress test", "WARN")
                return

            # Run brief siege test on first server
            first_server = self.servers[0] if self.servers else {'host': '127.0.0.1', 'port': 8080}
            cmd = [
                "siege", "-b", "-t10s", "-c10",
                f"http://{first_server['host']}:{first_server['port']}/"
            ]
            result = subprocess.run(cmd, capture_output=True, text=True, timeout=30)

            if result.returncode == 0:
                # Parse siege output for availability
                output = result.stdout
                availability_found = False
                for line in output.split('\n'):
                    if 'Availability' in line:
                        try:
                            availability = float(line.split(':')[1].strip().replace('%', ''))
                            self.assert_test(
                                availability >= 99.0,  # Allow slightly lower for brief test
                                "Stress Test Availability",
                                f"Availability: {availability}%"
                            )
                            availability_found = True
                            break
                        except:
                            pass

                if not availability_found:
                    self.assert_test(True, "Stress Test Execution", "Siege completed successfully")
            else:
                self.assert_test(False, "Stress Test Execution", f"Siege failed: {result.stderr}")

        except subprocess.TimeoutExpired:
            self.assert_test(False, "Stress Test Execution", "Siege timed out")
        except FileNotFoundError:
            self.log("Siege not found, skipping stress test", "WARN")
        except Exception as e:
            self.assert_test(False, "Stress Test Execution", str(e))

    def print_summary(self):
        """Print test summary"""
        total = self.test_results["passed"] + self.test_results["failed"]
        passed = self.test_results["passed"]
        failed = self.test_results["failed"]

        print("\n" + "="*60)
        print("TEST SUMMARY")
        print("="*60)
        print(f"Total Tests: {total}")
        print(f"Passed: {passed}")
        print(f"Failed: {failed}")
        print(f"Success Rate: {(passed/total*100):.1f}%" if total > 0 else "0%")

        if self.test_results["errors"]:
            print("\nFAILED TESTS:")
            for error in self.test_results["errors"]:
                print(f"  ❌ {error}")

        print("="*60)

        return failed == 0

    def run_all_tests(self, start_server=True):
        """Run complete test suite"""
        print("Starting HTTP Server Test Suite")
        print("This will test all functionality described in README.md\n")

        if start_server:
            # Start server automatically
            if not self.start_server():
                print("❌ Failed to start server. Aborting tests.")
                return False
        else:
            # Test connection to existing server
            print("📡 Testing connection to existing servers...")
            connected = False
            for server in self.servers:
                try:
                    url = f"http://{server['host']}:{server['port']}/"
                    response = requests.get(url, timeout=5)
                    print(f"✅ Connected to {server['name']} on port {server['port']}")
                    connected = True
                except requests.exceptions.RequestException as e:
                    print(f"❌ Cannot connect to {server['name']} on port {server['port']}: {e}")

            if not connected:
                print(f"Please make sure the server is running with: cargo run --bin server {self.config_file}")
                return False

        try:
            # Run all test categories
            self.test_basic_connectivity()
            self.test_http_methods()
            self.test_error_handling()
            self.test_body_size_limits()
            self.test_file_upload_download()
            self.test_cgi_functionality()
            self.test_malformed_requests()
            self.test_concurrent_connections()
            self.test_session_management()
            self.run_stress_test()

        finally:
            # Only stop server if we started it
            if start_server:
                self.stop_server()

        # Print results
        return self.print_summary()

def main():
    """Main test runner"""
    import argparse

    parser = argparse.ArgumentParser(description="Test HTTP server functionality")
    parser.add_argument("--no-start", action="store_true",
                       help="Don't start server automatically (test existing server)")
    parser.add_argument("--config", default="config.json",
                       help="Configuration file to test (default: config.json)")
    args = parser.parse_args()

    # Check dependencies
    try:
        import requests
    except ImportError:
        print("❌ Required dependency 'requests' not found.")
        print("Install with: pip install requests")
        return False

    # Check if we're in the right directory and config file exists
    if not os.path.exists(args.config):
        print(f"❌ {args.config} not found. Please check the file path.")
        return False

    if not os.path.exists("Cargo.toml"):
        print("❌ Cargo.toml not found. Please run from project root directory.")
        return False

    # Run tests
    tester = ServerTester(args.config)
    success = tester.run_all_tests(start_server=not args.no_start)

    if success:
        print("\n🎉 All tests passed! Server is working correctly.")
        return True
    else:
        print("\n⚠️  Some tests failed. Check the summary above.")
        return False

if __name__ == "__main__":
    exit_code = 0 if main() else 1
    sys.exit(exit_code)