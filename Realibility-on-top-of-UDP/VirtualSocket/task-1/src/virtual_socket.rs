use std::net::{ SocketAddr, UdpSocket };
use std::io::Result;
use rand::RngExt;

pub enum ReceiveResult {
    Received(String, SocketAddr),
    Dropped,
}

pub struct VirtualSocket {
    socket: UdpSocket,
}

impl VirtualSocket {
    pub fn new(address: &str) -> Result<Self> {
        let socket = UdpSocket::bind(address)?;
        Ok(Self { socket })
    }

    pub fn receive(&self, buffer: &mut [u8]) -> Result<ReceiveResult> {
        let (size, sender) = self.socket.recv_from(buffer)?;
        let message = String::from_utf8_lossy(&buffer[..size]).to_string();

        if message != "exit" && self.should_drop_packet() {
            return Ok(ReceiveResult::Dropped);
        }

        Ok(ReceiveResult::Received(message, sender))
    }

    pub fn should_drop_packet(&self) -> bool {
        let mut rng = rand::rng();
        let drop_rate = rng.random_range(0..100);

        drop_rate < 30
    }
}