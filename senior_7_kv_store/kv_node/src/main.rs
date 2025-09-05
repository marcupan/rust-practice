use std::{
    collections::HashMap,
    env,
    error::Error,
    net::SocketAddr,
    sync::Arc, // Atomically Reference Counted pointer for shared ownership
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader}, // For reading/writing lines
    net::{TcpListener, TcpStream},                   // Async TCP
    sync::Mutex,                                     // Async-aware Mutex
    task,                                            // For spawning tasks
};

// Type alias for our shared key-value store
type Db = Arc<Mutex<HashMap<String, String>>>;
// Type alias for the list of peer addresses
type PeerList = Arc<Vec<String>>;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // --- Argument Parsing (Basic) ---
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <client_port> <peer_port> <peer_addr_1> [peer_addr_2] ...", args[0]);
        eprintln!("Example: {} 7878 7879 127.0.0.1:7979 127.0.0.1:8079", args[0]);
        return Err("Invalid arguments".into());
    }

    let client_port = &args[1];
    let peer_port = &args[2];
    // Collect peer addresses (peer's PEER port addresses)
    let peers: PeerList = Arc::new(args[3..].to_vec());

    let client_addr = format!("0.0.0.0:{}", client_port);
    let peer_addr = format!("0.0.0.0:{}", peer_port);

    println!("Node starting...");
    println!(" - Listening for clients on: {}", client_addr);
    println!(" - Listening for peers on: {}", peer_addr);
    println!(" - Known peers: {:?}", *peers);

    // --- Shared State Initialization ---
    // Create the shared key-value store (HashMap protected by Mutex and Arc)
    let db: Db = Arc::new(Mutex::new(HashMap::new()));

    // --- Start Listeners ---
    let db_clone_client = db.clone();
    let peers_clone_client = peers.clone();
    // Spawn task for client listener
    let client_listener_task = task::spawn(async move {
        listen_for_clients(&client_addr, db_clone_client, peers_clone_client).await
    });

    let db_clone_peer = db.clone();
    // Spawn task for peer listener
    let peer_listener_task = task::spawn(async move {
        listen_for_peers(&peer_addr, db_clone_peer).await
    });

    // Wait for listeners to finish (they won't normally, unless error)
    let client_res = client_listener_task.await?;
    let peer_res = peer_listener_task.await?;

    if let Err(e) = client_res {
        eprintln!("Client listener error: {}", e);
    }
    if let Err(e) = peer_res {
        eprintln!("Peer listener error: {}", e);
    }

    Ok(())
}

// --- Client Listener Logic ---

async fn listen_for_clients(addr: &str, db: Db, peers: PeerList) -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind(addr).await?;
    println!("Client listener active on {}", addr);

    loop {
        // Accept incoming client connections
        let (stream, client_socket_addr) = listener.accept().await?;
        println!("Accepted client connection from: {}", client_socket_addr);

        // Clone Arc pointers for the new task
        let db_clone = db.clone();
        let peers_clone = peers.clone();

        // Spawn a new task to handle each client connection concurrently
        task::spawn(async move {
            if let Err(e) = handle_client_connection(stream, db_clone, peers_clone).await {
                eprintln!("Error handling client {}: {}", client_socket_addr, e);
            } else {
                println!("Client connection closed: {}", client_socket_addr);
            }
        });
    }
    // Note: This loop doesn't normally exit. Return type added for consistency.
    // Ok(())
}

async fn handle_client_connection(
    mut stream: TcpStream,
    db: Db,
    peers: PeerList,
) -> Result<(), Box<dyn Error>> {
    // Use BufReader for efficient line reading
    let (reader, mut writer) = stream.split();
    let mut buf_reader = BufReader::new(reader);
    let mut line = String::new();

    // Read commands line by line
    loop {
        line.clear();
        match buf_reader.read_line(&mut line).await {
            Ok(0) => {
                // Connection closed by client EOF
                println!("Client closed connection.");
                return Ok(());
            }
            Ok(_) => {
                // Trim newline characters
                let command_str = line.trim();
                if command_str.is_empty() { continue }; // Skip empty lines

                println!("Received client command: {}", command_str);

                // Parse and handle the command
                match parse_and_execute_client_command(command_str, db.clone(), peers.clone()).await {
                    Ok(response) => {
                        // Send response back to client
                        writer.write_all(response.as_bytes()).await?;
                        writer.write_all(b"\n").await?; // Add newline delimiter
                        writer.flush().await?; // Ensure data is sent
                    }
                    Err(e) => {
                        // Send error response back to client
                        let error_response = format!("ERR {}", e);
                        eprintln!("Command error: {}", error_response); // Log error server-side
                        writer.write_all(error_response.as_bytes()).await?;
                        writer.write_all(b"\n").await?;
                        writer.flush().await?;
                        // Decide if we should close connection on error, here we continue
                    }
                }
            }
            Err(e) => {
                // IO error reading from stream
                eprintln!("Error reading from client stream: {}", e);
                return Err(e.into()); // Propagate error
            }
        }
    }
}

async fn parse_and_execute_client_command(
    command_str: &str,
    db: Db,
    peers: PeerList,
) -> Result<String, Box<dyn Error>> {
    let parts: Vec<&str> = command_str.splitn(3, ' ').collect();

    match parts.get(0) {
        Some(&"GET") => {
            if let Some(key) = parts.get(1) {
                let store = db.lock().await; // Lock the mutex
                match store.get(*key) {
                    Some(value) => Ok(format!("OK {}", value)),
                    None => Err("Key not found".into()),
                }
                // Mutex guard `store` is dropped here, releasing the lock
            } else {
                Err("GET command requires a key".into())
            }
        }
        Some(&"SET") => {
            if let (Some(key), Some(value)) = (parts.get(1), parts.get(2)) {
                // --- Update Local Store ---
                { // Explicit scope to ensure mutex is unlocked before replication
                    let mut store = db.lock().await;
                    store.insert(key.to_string(), value.to_string());
                    println!("Stored: {} = {}", key, value);
                } // Mutex unlocked here

                // --- Replicate to Peers (Asynchronously) ---
                let key_owned = key.to_string();
                let value_owned = value.to_string();
                task::spawn(async move {
                    replicate_set(key_owned, value_owned, peers).await;
                });

                Ok("OK".to_string()) // Respond OK to client quickly
            } else {
                Err("SET command requires a key and a value".into())
            }
        }
        _ => Err(format!("Invalid command: {}", command_str).into()),
    }
}

// --- Peer Listener Logic ---

async fn listen_for_peers(addr: &str, db: Db) -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind(addr).await?;
    println!("Peer listener active on {}", addr);

    loop {
        let (stream, peer_socket_addr) = listener.accept().await?;
        println!("Accepted peer connection from: {}", peer_socket_addr);
        let db_clone = db.clone();
        task::spawn(async move {
            if let Err(e) = handle_peer_connection(stream, db_clone).await {
                eprintln!("Error handling peer {}: {}", peer_socket_addr, e);
            } else {
                println!("Peer connection closed: {}", peer_socket_addr);
            }
        });
    }
    // Ok(())
}

async fn handle_peer_connection(
    mut stream: TcpStream,
    db: Db,
) -> Result<(), Box<dyn Error>> {
    let (reader, mut writer) = stream.split();
    let mut buf_reader = BufReader::new(reader);
    let mut line = String::new();

    // Peers typically send one command and disconnect (in this simple model)
    if buf_reader.read_line(&mut line).await? > 0 {
        let command_str = line.trim();
        println!("Received peer command: {}", command_str);

        match parse_and_execute_peer_command(command_str, db).await {
            Ok(response) => {
                writer.write_all(response.as_bytes()).await?;
                writer.write_all(b"\n").await?;
                writer.flush().await?;
            }
            Err(e) => {
                eprintln!("Peer command error: {}", e);
                // Optionally send error back to peer
                let err_resp = format!("ERR Peer {}", e);
                writer.write_all(err_resp.as_bytes()).await?;
                writer.write_all(b"\n").await?;
                writer.flush().await?;
            }
        }
    }

    Ok(()) // Assume peer disconnects after one command
}

async fn parse_and_execute_peer_command(
    command_str: &str,
    db: Db,
) -> Result<String, Box<dyn Error>> {
    let parts: Vec<&str> = command_str.splitn(3, ' ').collect();

    match parts.get(0) {
        Some(&"REPLICATE_SET") => {
            if let (Some(key), Some(value)) = (parts.get(1), parts.get(2)) {
                let mut store = db.lock().await;
                store.insert(key.to_string(), value.to_string());
                println!("Replicated via peer: {} = {}", key, value);
                Ok("OK REPLICATED".to_string())
            } else {
                Err("REPLICATE_SET requires key and value".into())
            }
        }
        _ => Err(format!("Invalid peer command: {}", command_str).into()),
    }
}

// --- Replication Logic ---

async fn replicate_set(key: String, value: String, peers: PeerList) {
    let command = format!("REPLICATE_SET {} {}", key, value);

    // Iterate through known peer addresses
    for peer_addr in peers.iter() {
        let command_clone = command.clone(); // Clone command for this task
        let peer_addr_clone = peer_addr.clone(); // Clone peer address

        // Spawn a separate task for each replication attempt
        // This prevents one slow/failed replication from blocking others
        task::spawn(async move {
            println!("Replicating SET {} to peer {}", key, peer_addr_clone);
            match TcpStream::connect(&peer_addr_clone).await {
                Ok(mut stream) => {
                    if let Err(e) = stream.write_all(command_clone.as_bytes()).await {
                        eprintln!("Failed to send replication to {}: {}", peer_addr_clone, e);
                        return;
                    }
                    if let Err(e) = stream.write_all(b"\n").await {
                        eprintln!("Failed to send newline replication to {}: {}", peer_addr_clone, e);
                        return;
                    }
                    if let Err(e) = stream.flush().await {
                        eprintln!("Failed to flush replication to {}: {}", peer_addr_clone, e);
                        return;
                    }

                    // Optional: Wait for acknowledgment from the peer
                    let (reader, _) = stream.split();
                    let mut buf_reader = BufReader::new(reader);
                    let mut response = String::new();
                    match tokio::time::timeout(std::time::Duration::from_secs(2), buf_reader.read_line(&mut response)).await {
                        Ok(Ok(_)) if response.trim() == "OK REPLICATED" => {
                            println!("Replication acknowledged by {}", peer_addr_clone);
                        }
                        Ok(Ok(n)) if n == 0 => { // Peer closed connection
                            eprintln!("Replication connection closed by peer {} before ack", peer_addr_clone);
                        }
                        Ok(Ok(_)) => { // Unexpected response
                            eprintln!("Unexpected replication response from {}: {}", peer_addr_clone, response.trim());
                        }
                        Ok(Err(e)) => { // Read error
                            eprintln!("Error reading replication ack from {}: {}", peer_addr_clone, e);
                        }
                        Err(_) => { // Timeout
                            eprintln!("Timeout waiting for replication ack from {}", peer_addr_clone);
                        }
                    }
                    // Gracefully shut down write part to signal end
                    let _ = stream.shutdown().await;

                }
                Err(e) => {
                    eprintln!("Failed to connect to peer {} for replication: {}", peer_addr_clone, e);
                }
            }
        });
    }
}
