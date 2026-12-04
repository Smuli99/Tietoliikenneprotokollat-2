use std::net::UdpSocket;
use std::io::{Result, stdin};

fn main() -> Result<()> {
    let socket = UdpSocket::bind("127.0.0.1:0")?;
    let server_address = "127.0.0.1:8080";
    
    println!("Kirjoita palvelimelle lähetettävä viesti:");

    let mut message = String::new();
    stdin().read_line(&mut message)?;

    socket.send_to(message.as_bytes(), server_address)?;

    println!("Viesti lähetetty palvelimelle: {message}");

    Ok(())
}
