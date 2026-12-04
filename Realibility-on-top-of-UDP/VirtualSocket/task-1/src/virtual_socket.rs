use std::net::{ SocketAddr, UdpSocket };
use std::io::Result;
use std::thread;
use std::time::Duration;
use rand::RngExt;

pub enum ReceiveResult {
    Received(Vec<u8>, SocketAddr),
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

        // random packet drop
        if self.should_drop_packet() {
            return Ok(ReceiveResult::Dropped);
        }

        // random delay
        thread::sleep(self.random_delay());

        // random bit error
        if self.should_corrupt_packet() {
            self.corrupt_packet(buffer, size);
        }

        let data = buffer[..size].to_vec();

        Ok(ReceiveResult::Received(data, sender))
    }

    // drops packet 30% of the time
    fn should_drop_packet(&self) -> bool {
        let drop_rate = self.random_range(0, 100);
        drop_rate < 30
    }

    // corrupts packet 20% of the time
    fn should_corrupt_packet(&self) -> bool {
        let corrupt_rate = self.random_range(0, 100);
        corrupt_rate < 20
    }

    // corrupts packet from random bytes random bit
    fn corrupt_packet(&self, buffer: &mut [u8], size: usize) {
        if size == 0 { return; }

        let byte_index = self.random_range(0, size);
        let bit_index = self.random_range(0, 8);
        println!("Corrupting packet");
        buffer[byte_index] ^= 1 << bit_index;
    }

    // random delay 0-2000ms
    fn random_delay(&self) -> Duration {
        let delay = self.random_range(0, 2000);
        Duration::from_millis(delay as u64)
    }

    fn random_range(&self, min: usize, max: usize) -> usize {
        if min > max { return min; }

        let mut rng = rand::rng();
        rng.random_range(min..max)
    }
}