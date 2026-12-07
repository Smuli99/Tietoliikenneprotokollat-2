use std::io::Result;

use server::reliability::protocol::Mode;
use server::reliability::Reliability;
use server::virtual_socket::VirtualSocketConfig;

fn main() -> Result<()> {
    let mut receiver = Reliability::new(
        "127.0.0.1:8080",
        VirtualSocketConfig::corrupt_percent_only(30),
        Mode::AckNack
    )?;

    println!("Virtual Socket server is running on port 8080...");

    loop {
        let Some(data) = receiver.receive_reliably()? else {
            continue;
        };

        let message = String::from_utf8_lossy(&data);

        if message.trim() == "exit" {
            println!("Client requested shutdown. Stopping server...");
            break;
        }

        println!("Received message: {message}");
    }

    println!("Server stopped.");
    Ok(())
}
