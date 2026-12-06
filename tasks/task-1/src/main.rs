use std::io::Result;
use server::reliability::packet::Packet;
use server::virtual_socket::{ReceiveResult, VirtualSocket, VirtualSocketConfig};

fn main() -> Result<()> {
    let socket = VirtualSocket::new("127.0.0.1:8080", VirtualSocketConfig::corrupt_percent_only(30))?;
    println!("Virtual Socket server is running on port 8080...");

    let mut buffer = [0; 1024];

    loop {
        match socket.receive(&mut buffer)? {
            ReceiveResult::Received(data, sender) => match Packet::from_bytes(&data) {
                Some(packet) if packet.is_valid() => {
                    let message = String::from_utf8_lossy(&packet.payload);

                    if message.trim() == "exit" {
                        println!("Client {sender} requested shutdown. Stopping server...");
                        break;
                    }

                    println!("Received message from {sender}: {message}");
                }
                _ => println!{"Corrupted packet from {sender} discarded."},
            },

            ReceiveResult::Dropped => println!("Packet was dropped!")
        }
    }

    println!("Server stopped.");

    Ok(())
}
