use std::net::SocketAddr;
use std::time::{Duration, Instant};
use std::io::{Error, ErrorKind, Result};
use crate::gbn::protocol::{Receiver, Sender};
use crate::reliability::packet::Packet;
use crate::virtual_socket::{ReceiveResult, VirtualSocket, VirtualSocketConfig};

pub mod protocol;

const DEFAULT_MAX_RETRIES: usize = 20;

fn describe(bytes: &[u8]) -> String {
    match Packet::from_bytes(bytes) {
        Some(packet) if packet.is_valid() => {
            format!("{:?} seq={}", packet.packet_type, packet.sequence_number)
        }
        _ => "CORRUPTED".to_string(),
    }
}

// tulostaa vain, jos ympäristömuuttuja RDT_TRACE on asetettu
fn trace(message: &str) {
    if std::env::var_os("RDT_TRACE").is_some() {
        println!("  {message}");
    }
}

fn is_timeout(error: &Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
}

pub struct GbnTransport {
    socket: VirtualSocket,
    sender: Sender,
    receiver: Receiver,
    timeout: Duration,
    max_retries: usize,
    deadline: Option<Instant>,
    retries: usize,
}

impl GbnTransport {
    pub fn new(address: &str, config: VirtualSocketConfig, window: usize, timeout: Duration) -> Result<Self> {
        Ok(Self {
            socket: VirtualSocket::new(address, config)?,
            sender: Sender::new(window),
            receiver: Receiver::new(),
            timeout,
            max_retries: DEFAULT_MAX_RETRIES,
            deadline: None,
            retries: 0,
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn set_max_retries(&mut self, retries: usize) {
        self.max_retries = retries;
    }

    pub fn send(&mut self, data: &[u8], to: &str) -> Result<()> {
        loop {
            if let Some(packet) = self.sender.send(data) {
                trace(&format!(
                    "send {} (in flight: {})",
                    describe(&packet),
                    self.sender.in_flight(),
                ));
                self.socket.send_to(&packet, to)?;

                // ajastin kuluu vanihimalle paketille ja käynnistetään, kun mitään ei ole kuittaamatta
                if self.deadline.is_none() {
                    self.deadline = Some(Instant::now() + self.timeout);
                }

                return Ok(());
            }

            trace("window full, waiting for ACKs");
            self.wait_for_ack(to)?;
        }
    }

    // odottaa kunnes kaikki lähetetyt paketit on kuitattu
    pub fn flush(&mut self, to: &str) -> Result<()> {
        while self.sender.in_flight() > 0 {
            self.wait_for_ack(to)?;
        }

        Ok(())
    }

    // odottaa yhtä pakettia
    pub fn receive_reliably(&mut self) -> Result<Option<Vec<u8>>> {
        self.socket.set_read_timeout(None)?;
        let mut buffer = [0u8; 1024];

        match self.socket.receive(&mut buffer)? {
            ReceiveResult::Received(data, from) => {
                trace(&format!("recv {}", describe(&data)));

                let (reply, payload) = self.receiver.on_packet(&data);

                if let Some(reply) = reply {
                    trace(&format!("send {}", describe(&reply)));
                    self.socket.send_to(&reply, &from.to_string())?;
                }

                if payload.is_none() {
                    trace("not passed to application (corrupted, out of oded or dublicate)");
                }

                Ok(payload)
            }

            ReceiveResult::Dropped => Ok(None)
        }
    }

    fn wait_for_ack(&mut self, to: &str) -> Result<bool> {
        let timeout = self.timeout;
        let deadline = *self.deadline.get_or_insert_with(|| Instant::now() + timeout);

        let mut buffer = [0u8; 1024];
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());

            if remaining.is_zero() {
                break;
            }

            self.socket.set_read_timeout(Some(remaining))?;

            match self.socket.receive(&mut buffer) {
                Ok(ReceiveResult::Received(reply, _from)) => {
                    trace(&format!("recv {}", describe(&reply)));

                    if self.sender.on_ack(&reply) {
                        self.retries = 0;
                        self.deadline = if self.sender.in_flight() > 0 {
                            Some(Instant::now() + self.timeout)
                        } else {
                            None
                        };

                        trace(&format!("window moved (in flight: {})", self.sender.in_flight()));
                        return Ok(true);
                    }
                }

                Ok(ReceiveResult::Dropped) => {
                    // paketti pudotettu, odotus jatkuu
                }

                Err(error) if is_timeout(&error) => break,
                Err(error) => return Err(error),
            }
        }

        self.retries += 1;
        if self.retries >= self.max_retries {
            return Err(Error::new(
                ErrorKind::TimedOut,
                "no progress after maximum number of timeouts",
            ));
        }

        let packets = self.sender.on_timeout();
        trace(&format!("timeout: retransmitting {} packet(s)", packets.len()));

        for packet in packets {
            trace(&format!("send {}", describe(&packet)));
            self.socket.send_to(&packet, to)?;
        }

        self.deadline = Some(Instant::now() + self.timeout);
        Ok(false)
    }
}