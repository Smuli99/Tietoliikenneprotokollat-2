use std::net::{ SocketAddr, UdpSocket };
use std::io::Result;
use std::thread;
use std::time::Duration;
use rand::RngExt;

pub enum ReceiveResult {
    Received(Vec<u8>, SocketAddr),
    Dropped,
}

#[derive(Debug, Clone, Copy)]
pub struct VirtualSocketConfig {
    pub drop_percent: usize,
    pub corrupt_percent: usize,
    pub delay_percent: usize,
    pub min_delay_ms: usize,
    pub max_delay_ms: usize,
}

impl Default for VirtualSocketConfig {
    fn default() -> Self {
        Self {
            drop_percent: 30,
            corrupt_percent: 20,
            delay_percent: 100,
            min_delay_ms: 0,
            max_delay_ms: 2000,
        }
    }
}

impl VirtualSocketConfig {
    pub fn drop_percent_only(drop_percent: usize) -> Self {
        Self {
            drop_percent,
            corrupt_percent: 0,
            delay_percent: 0,
            min_delay_ms: 0,
            max_delay_ms: 0,
        }
    }
    
    pub fn corrupt_percent_only(corrupt_percent: usize) -> Self {
        Self {
            drop_percent: 0,
            corrupt_percent,
            delay_percent: 0,
            min_delay_ms: 0,
            max_delay_ms: 0,
        }
    }
}

pub struct VirtualSocket {
    socket: UdpSocket,
    config: VirtualSocketConfig,
}

impl VirtualSocket {
    pub fn new(address: &str, config: VirtualSocketConfig) -> Result<Self> {
        let socket = UdpSocket::bind(address)?;
        Ok(Self { socket, config })
    }

    pub fn receive(&self, buffer: &mut [u8]) -> Result<ReceiveResult> {
        let (size, sender) = self.socket.recv_from(buffer)?;

        // random packet drop
        if self.should_drop_packet() {
            return Ok(ReceiveResult::Dropped);
        }

        // random delay
        if self.should_delay_packet() {
            thread::sleep(self.random_delay());
        }

        // random bit error
        if self.should_corrupt_packet() {
            self.corrupt_packet(buffer, size);
        }

        let data = buffer[..size].to_vec();

        Ok(ReceiveResult::Received(data, sender))
    }

    fn should_drop_packet(&self) -> bool {
        self.random_event(self.config.drop_percent)
    }

    fn should_corrupt_packet(&self) -> bool {
        self.random_event(self.config.corrupt_percent)
    }

    fn should_delay_packet(&self) -> bool {
        self.random_event(self.config.delay_percent)
    }

    fn random_event(&self, percent: usize) -> bool {
        let mut rng = rand::rng();
        rng.random_range(0..100) < percent
    }

    // corrupts packet random bit in random byte
    fn corrupt_packet(&self, buffer: &mut [u8], size: usize) {
        if size == 0 { return; }

        let byte_index = self.random_range(0, size);
        let bit_index = self.random_range(0, 8);
        println!("Corrupting packet");
        buffer[byte_index] ^= 1 << bit_index;
    }

    fn random_delay(&self) -> Duration {
        let delay = self.random_range(self.config.min_delay_ms, self.config.max_delay_ms);
        Duration::from_millis(delay as u64)
    }

    fn random_range(&self, min: usize, max: usize) -> usize {
        if min >= max { return min; }

        let mut rng = rand::rng();
        rng.random_range(min..max)
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn send_to(&self, data: &[u8], address: &str) -> Result<()> {
        self.socket.send_to(data, address)?;
        Ok(())
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> Result<()> {
        self.socket.set_read_timeout(timeout)
    }
}