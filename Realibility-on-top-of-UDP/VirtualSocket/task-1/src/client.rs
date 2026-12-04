use std::net::UdpSocket;
use std::io::{stdin, stdout, Result, Write};

fn main() -> Result<()> {
    let socket = UdpSocket::bind("127.0.0.1:0")?;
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

        socket.send_to(message.as_bytes(), server_address)?;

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
