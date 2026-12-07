use std::io::{Error, ErrorKind, Result};
use std::net::SocketAddr;
use std::time::Duration;
use crate::reliability::protocol::{Mode, Receiver, Sender};
use crate::virtual_socket::{ReceiveResult, VirtualSocket, VirtualSocketConfig};

pub mod checksum;
pub mod packet;
pub mod protocol;

const MAX_RETRIES: usize = 10;
const REPLY_TIMEOUT: Duration = Duration::from_millis(300);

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

        for _attempt in 0..MAX_RETRIES {
            self.socket.send_to(&packet, to)?;

            let reply = self.read()?;
            if self.sender.on_reply(reply.as_deref()) {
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
                    self.socket.send_to(&reply, &from.to_string())?;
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