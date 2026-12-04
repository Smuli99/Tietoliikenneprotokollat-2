use std::net::UdpSocket;
use std::io::Result;

fn main() -> Result<()> {
    let socket = UdpSocket::bind("127.0.0.1:8080")?;
    println!("UDP-palvelin käynnissä portissa 8080...");

    let mut buffer = [0; 1024];
    
    let (size, sender) = socket.recv_from(&mut buffer)?;
    let message = String::from_utf8_lossy(&buffer[..size]);
    println!("Vastaanotettu viesti osoitteesta {sender}: {message}");

    Ok(())
}
