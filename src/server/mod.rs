// ✓ Implement the main server logic
// ✓ Single-threaded event loop using mio (cross-platform)
// ✓ Handle multiple servers on different ports  
// ✓ Non-blocking I/O for all operations
// - Request timeout handling
// ✓ Static file serving
// ✓ Route matching and handling
// ✓ CGI integration

mod socket;
mod streaming_connection;
mod event_manager;
mod file_server;
mod server;
mod routing;

// Export the main VirtualHostManager struct for use by main.rs
pub use server::VirtualHostManager;

