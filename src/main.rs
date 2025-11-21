mod config;
mod error;
mod http;
mod server;
mod cgi;
mod auth;

use std::env;
use std::process;

use config::Config;
use server::VirtualHostManager;

fn main() {
    let args: Vec<String> = env::args().collect();
    
    let config_path = if args.len() > 1 {
        &args[1]
    } else {
        "config.json"
    };

    // Load configuration file
    let config = match Config::from_file(config_path) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("Error loading configuration: {}", e);
            process::exit(1);
        }
    };

    // Create and run the virtual host manager
    let mut vhost_manager = match VirtualHostManager::new(config) {
        Ok(manager) => manager,
        Err(e) => {
            eprintln!("Error creating virtual host manager: {}", e);
            process::exit(1);
        }
    };

    if let Err(e) = vhost_manager.run() {
        eprintln!("Virtual host manager error: {}", e);
        process::exit(1);
    }
}