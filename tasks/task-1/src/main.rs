use std::io::Result;
use std::time::Duration;
use server::gbn::GbnTransport;
use server::virtual_socket::VirtualSocketConfig;

fn main() -> Result<()> {
    let config = VirtualSocketConfig {
        drop_percent: 10,
        corrupt_percent: 10,
        delay_percent: 50,
        min_delay_ms: 0,
        max_delay_ms: 20,
    };

    let timeout = Duration::from_millis(500);

    let mut receiver = GbnTransport::new("127.0.0.1:8080", config, 1, timeout)?;
    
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
