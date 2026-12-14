use std::io::{Error, ErrorKind, Result};
use std::net::SocketAddr;
use std::time::Duration;
use crate::reliability::packet::Packet;
use crate::reliability::protocol::{Mode, Receiver, Sender};
use crate::virtual_socket::{ReceiveResult, VirtualSocket, VirtualSocketConfig};

pub mod checksum;
pub mod packet;
pub mod protocol;

const MAX_RETRIES: usize = 10;
const REPLY_TIMEOUT: Duration = Duration::from_millis(300);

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

pub struct Reliability {
    socket: VirtualSocket,
    sender: Sender,
    receiver: Receiver,
}

impl Reliability {
    pub fn new(address: &str, config: VirtualSocketConfig, mode: Mode) -> Result<Self> {
        Ok(Self {
            socket: VirtualSocket::new(address, config)?,
            sender: Sender::new(mode),
            receiver: Receiver::new(mode),
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn send_reliably(&mut self, data: &[u8], to: &str) -> Result<()> {
        let packet = self.sender.data_packet(data);
        self.socket.set_read_timeout(Some(REPLY_TIMEOUT))?;

        for attempt in 0..MAX_RETRIES {
            trace(&format!("send {} (attempt {})", describe(&packet), attempt + 1));
            self.socket.send_to(&packet, to)?;

            let reply = self.read()?;
            match &reply {
                Some(bytes) => trace(&format!("recv {}", describe(bytes))),
                None => trace("recv nothing (timeout)"),
            }

            if self.sender.on_reply(reply.as_deref()) {
                trace("delivered");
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
                trace(&format!("recv {}", describe(&data)));
                let (reply, payload) = self.receiver.on_packet(&data);

                if let Some(reply) = reply {
                    trace(&format!("send {}", describe(&reply)));
                    self.socket.send_to(&reply, &from.to_string())?;
                }

                if payload.is_none() {
                    trace("not passed to application (corrupted or duplicate)");
                }

                Ok(payload)
            }

            ReceiveResult::Dropped => Ok(None),
        }
    }

    fn read(&self) -> Result<Option<Vec<u8>>> {
        let mut buffer = [0u8; 1024];

        match self.socket.receive(&mut buffer) {
            Ok(ReceiveResult::Received(data, _)) => Ok(Some(data)),
            Ok(ReceiveResult::Dropped) => Ok(None),
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
}