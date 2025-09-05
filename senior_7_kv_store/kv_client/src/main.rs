use std::{env, error::Error, process};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // --- Argument Parsing ---
    let args: Vec<String> = env::args().collect();

    if args.len() < 4 {
        print_usage(&args[0]);
        process::exit(1);
    }

    let node_addr = &args[1]; // e.g., 127.0.0.1:7878 (Node's CLIENT port)
    let command = &args[2];
    let key = &args[3];
    let value = args.get(4); // Optional value for SET

    // --- Format Command ---
    let command_string = match command.as_str() {
        "get" | "GET" => format!("GET {}", key),
        "set" | "SET" => {
            if let Some(val) = value {
                format!("SET {} {}", key, val)
            } else {
                eprintln!("Error: SET command requires a value.");
                print_usage(&args[0]);
                process::exit(1);
            }
        }
        _ => {
            eprintln!("Error: Invalid command '{}'. Use 'get' or 'set'.", command);
            print_usage(&args[0]);
            process::exit(1);
        }
    };

    // --- Connect and Send ---
    println!("Connecting to node at {}...", node_addr);
    match TcpStream::connect(node_addr).await {
        Ok(mut stream) => {
            println!("Connected. Sending command: {}", command_string);
            // Add newline delimiter
            stream.write_all(command_string.as_bytes()).await?;
            stream.write_all(b"\n").await?;
            stream.flush().await?; // Ensure command is sent

            // --- Read Response ---
            let (reader, _) = stream.split(); // Split stream for reading
            let mut buf_reader = BufReader::new(reader);
            let mut response_line = String::new();

            println!("Waiting for response...");
            match buf_reader.read_line(&mut response_line).await {
                Ok(0) => {
                    println!("Connection closed by server without response.");
                }
                Ok(_) => {
                    println!("Server Response: {}", response_line.trim());
                }
                Err(e) => {
                    eprintln!("Error reading response from server: {}", e);
                }
            }
            // Gracefully shut down write part (optional, good practice)
            let _ = stream.shutdown().await;
        }
        Err(e) => {
            eprintln!("Error connecting to node {}: {}", node_addr, e);
            process::exit(1);
        }
    }

    Ok(())
}

fn print_usage(program_name: &str) {
    eprintln!("\nSimple KV Client");
    eprintln!("Usage:");
    eprintln!("  {} <node_address:port> get <key>", program_name);
    eprintln!("  {} <node_address:port> set <key> <value>", program_name);
    eprintln!("\nExample:");
    eprintln!("  {} 127.0.0.1:7878 get mykey", program_name);
    eprintln!("  {} 127.0.0.1:7878 set mykey \"hello world\"", program_name);
}
