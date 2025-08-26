use localhost::http::HttpRequest;
fn main() {
    println!("=== HTTP Request Parser Manual Test ===\n");

    // Test 1: Basic GET
    test_basic_get();
    
    // Test 2: POST with body
    test_post_with_body();
    
    // Test 3: Query parameters
    test_query_params();
    
    // Test 4: Cookies
    test_cookies();
    
    // Test 5: Chunked encoding
    test_chunked();
    
    // Test 6: Error cases
    test_errors();
    
    println!("=== All tests completed! ===");
}

fn test_basic_get() {
    println!("🧪 Test 1: Basic GET Request");
    let request_data = b"GET /index.html HTTP/1.1\r\nHost: localhost:8080\r\nUser-Agent: TestClient\r\n\r\n";
    
    match HttpRequest::parse(request_data) {
        Ok(request) => {
            println!("✅ SUCCESS");
            println!("   Method: {:?}", request.method);
            println!("   URI: {}", request.uri);
            println!("   Version: {}", request.version);
            if let Some(host) = request.headers.get("host") {
                println!("   Host: {}", host);
            }
            println!("   Body length: {} bytes", request.body.len());
        }
        Err(e) => println!("❌ FAILED: {}", e),
    }
    println!();
}

fn test_post_with_body() {
    println!("🧪 Test 2: POST with Body");
    let request_data = b"POST /api/users HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 25\r\n\r\n{\"name\": \"John\", \"age\": 30}";
    
    match HttpRequest::parse(request_data) {
        Ok(request) => {
            println!("✅ SUCCESS");
            println!("   Method: {:?}", request.method);
            println!("   URI: {}", request.uri);
            println!("   Body: {}", String::from_utf8_lossy(&request.body));
        }
        Err(e) => println!("❌ FAILED: {}", e),
    }
    println!();
}

fn test_query_params() {
    println!("🧪 Test 3: Query Parameters");
    let request_data = b"GET /search?name=John%20Doe&age=25&active HTTP/1.1\r\nHost: localhost\r\n\r\n";
    
    match HttpRequest::parse(request_data) {
        Ok(request) => {
            println!("✅ SUCCESS");
            println!("   Full URI: {}", request.uri);
            
            let params = request.query_params();
            println!("   Parsed Parameters:");
            for (key, value) in &params {
                println!("     {} = '{}'", key, value);
            }
        }
        Err(e) => println!("❌ FAILED: {}", e),
    }
    println!();
}

fn test_cookies() {
    println!("🧪 Test 4: Cookies");
    let request_data = b"GET /dashboard HTTP/1.1\r\nHost: localhost\r\nCookie: session=abc123; user=john_doe; theme=\"dark\"\r\n\r\n";
    
    match HttpRequest::parse(request_data) {
        Ok(request) => {
            println!("✅ SUCCESS");
            
            let cookies = request.cookies();
            println!("   Parsed Cookies:");
            for (name, value) in &cookies {
                println!("     {} = '{}'", name, value);
            }
        }
        Err(e) => println!("❌ FAILED: {}", e),
    }
    println!();
}

fn test_chunked() {
    println!("🧪 Test 5: Chunked Transfer");
    let request_data = b"POST /upload HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nHello\r\n6\r\nWorld!\r\n0\r\n\r\n";
    
    match HttpRequest::parse(request_data) {
        Ok(request) => {
            println!("✅ SUCCESS");
            println!("   Method: {:?}", request.method);
            println!("   Reconstructed body: '{}'", String::from_utf8_lossy(&request.body));
            println!("   Body length: {} bytes", request.body.len());
        }
        Err(e) => println!("❌ FAILED: {}", e),
    }
    println!();
}

fn test_errors() {
    println!("🧪 Test 6: Error Handling");
    
    let test_cases: &[(&str, &[u8])] = &[
        ("Malformed request line", b"GET /path\r\nHost: localhost\r\n\r\n"),
        ("Directory traversal", b"GET /../../../etc/passwd HTTP/1.1\r\nHost: localhost\r\n\r\n"),
        ("Missing Host header", b"GET /path HTTP/1.1\r\n\r\n"),
        ("Invalid chunked data", b"POST /upload HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\nXX\r\ndata\r\n"),
    ];
    
    for (description, data) in test_cases {
        print!("   {}: ", description);
        match HttpRequest::parse(data) {
            Ok(_) => println!("❌ Should have failed!"),
            Err(e) => {
                println!("✅ Correctly failed");
                println!("     Error: {}", e);
            }
        }
    }
    println!();
}