use std::io::{stdin, stdout, Result, Write};
use server::reliability::packet::{Packet, PacketType};
use server::virtual_socket::{VirtualSocket, VirtualSocketConfig};

fn main() -> Result<()> {
    let socket = VirtualSocket::new("127.0.0.1:0", VirtualSocketConfig::corrupt_percent_only(0))?;
    let server_address = "127.0.0.1:8080";

    println!("UDP client started.");
    println!("Type a message and press Enter to send it.");
    println!("Type 'exit' to stop the client and server.");
    println!("------------------------------------------");

    loop {
        let mut message = String::new();

        print!("Enter message: ");
        stdout().flush()?;
        stdin().read_line(&mut message)?;

        message = message.trim().to_string();
        let packet = Packet::new(PacketType::Data, 0, message.as_bytes().to_vec());
        socket.send_to(&packet.to_bytes(), server_address)?;

        println!("Message sent: {message}");
        println!();

        if message == "exit" {
            println!("Stopping client...");
            break;
        }
    }

    println!("Client stopped.");

    Ok(())
}
