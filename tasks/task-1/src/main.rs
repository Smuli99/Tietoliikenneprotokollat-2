use std::io::Result;
use server::virtual_socket::{ReceiveResult, VirtualSocket, VirtualSocketConfig};

fn main() -> Result<()> {
    let socket = VirtualSocket::new("127.0.0.1:8080", VirtualSocketConfig::default())?;
    println!("Virtual Socket server is running on port 8080...");

    let mut buffer = [0; 1024];

    loop {
        let result = socket.receive(&mut buffer)?;
        match result {
            ReceiveResult::Received(data, sender) => {
                let message = String::from_utf8_lossy(&data);

                if message.trim() == "exit" {
                    println!("Client {sender} requested shutdown. Stopping server...");
                    break;
                }

                println!("Received message from {sender}: {message}");
            }

            ReceiveResult::Dropped => println!("Packet was dropped!")
        }
    }

    println!("Server stopped.");

    Ok(())
}
