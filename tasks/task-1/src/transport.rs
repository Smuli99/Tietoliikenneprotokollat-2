use std::net::SocketAddr;
use std::time::{Duration, Instant};
use std::io::{Error, ErrorKind, Result};
use crate::reliability::packet::Packet;
use crate::transport::protocol::{Receiver, Sender};
use crate::virtual_socket::{ReceiveResult, VirtualSocket, VirtualSocketConfig};

pub mod protocol;

const MAX_RETRIES: usize = 20;

fn describe(bytes: &[u8]) -> String {
    match Packet::from_bytes(bytes) {
        Some(packet) if packet.is_valid() => {
            format!("{:?} seq={}", packet.packet_type, packet.sequence_number)
        }
        _ => "CORRUPTED".to_string(),
    }
}

// tulostaa vain kun RDT_TRACE on asetettu
fn trace(message: &str) {
    if std::env::var("RDT_TRACE").is_ok() {
        println!("  {message}");
    }
}

pub struct Transport {
    socket: VirtualSocket,
    sender: Sender,
    receiver: Receiver,
    timeout: Duration,
}

impl Transport {
    pub fn new(address: &str, config: VirtualSocketConfig, timeout: Duration) -> Result<Self> {
        let socket = VirtualSocket::new(address, config)?;
        let sender = Sender::new();
        let receiver = Receiver::new();

        Ok(Self { socket, sender, receiver, timeout })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn send_reliably(&mut self, data: &[u8], to: &str) -> Result<()> {
        let packet = self.sender.data_packet(data);

        for attempt in 1..=MAX_RETRIES {
            trace(&format!("send {} (attempt {})", describe(&packet), attempt));
            self.socket.send_to(&packet, to)?;

            // aikaraja
            let deadline = Instant::now() + self.timeout;

            if self.wait_for_ack(deadline)? {
                trace("Delivered");
                return Ok(());
            }
        }

        Err(Error::new(
            ErrorKind::TimedOut,
            "no delivery after maximum number of retries",
        ))
    }

    pub fn receive_reliably(&mut self) -> Result<Option<Vec<u8>>> {
        self.socket.set_read_timeout(None)?;
        let mut buffer = [0u8; 1024];

        match self.socket.receive(&mut buffer)? {
            ReceiveResult::Received(data, from) => {
                let (reply, payload) = self.receiver.on_packet(&data);

                if let Some(reply) = reply {
                    trace(&format!("send {}", describe(&reply)));
                    self.socket.send_to(&reply, &from.to_string())?;
                }

                Ok(payload)
            }

            ReceiveResult::Dropped => Ok(None),
        }
    }

    fn wait_for_ack(&mut self, deadline: Instant) -> Result<bool> {
        let mut buffer = [0u8; 1024];

        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());

            if remaining.is_zero() {
                return Ok(false);
            }

            self.socket.set_read_timeout(Some(remaining))?;

            match self.socket.receive(&mut buffer) {
                Ok(ReceiveResult::Received(reply, _addr)) => {
                    trace(&format!("recv {}", describe(&reply)));

                    if self.sender.on_reply(&reply) {
                        return Ok(true);
                    }
                }

                Ok(ReceiveResult::Dropped) => {
                    // Paketti pudotettiin, jatketaan..
                }

                Err(error) => {
                    match error.kind() {
                        ErrorKind::WouldBlock | ErrorKind::TimedOut => {
                            return Ok(false);
                        }
                        _ => return Err(error),
                    }
                }
            }
        }
    }
}