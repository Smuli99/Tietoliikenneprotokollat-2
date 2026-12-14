use crate::reliability::packet::{Packet, PacketType};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    AckNack,
    AckOnly,
    NackOnly,
}

impl Mode {
    pub fn from_arg(arg: &str) -> Option<Mode> {
        match arg.trim().to_lowercase().as_str()  { 
            "ack-nack" => Some(Mode::AckNack),
            "ack-only" => Some(Mode::AckOnly),
            "nack-only" => Some(Mode::NackOnly),
            _ => None,
        }
    }
}

fn parse(bytes: &[u8]) -> Option<Packet> {
    Packet::from_bytes(bytes).filter(|packet| packet.is_valid())
}

// tekee ack tai nack paketin tyhjällä payloadilla
fn control(packet_type: PacketType, seq: u8) -> Vec<u8> {
    Packet::new(packet_type, seq, Vec::new()).to_bytes()
}

pub struct Sender {
    mode: Mode,
    seq: u8,
}

impl Sender {
    pub fn new(mode: Mode) -> Self {
        Self { mode, seq: 0 }
    }

    pub fn data_packet(&self, data: &[u8]) -> Vec<u8> {
        Packet::new(PacketType::Data, self.seq, data.to_vec()).to_bytes()
    }

    pub fn on_reply(&mut self, reply: Option<&[u8]>) -> bool {
        let delivered = match self.mode {
            Mode::AckNack | Mode::AckOnly => matches!(
                reply.and_then(parse),
                Some(packet)
                    if packet.packet_type == PacketType::Ack
                        && packet.sequence_number == self.seq
            ),

            Mode::NackOnly => match reply {
                None => true,
                Some(bytes) => match parse(bytes) {
                    None => false,
                    Some(packet) => packet.packet_type != PacketType::Nack
                },
            },
        };

        if delivered {
            self.seq ^= 1;
        }

        delivered
    }
}
pub struct Receiver {
    mode: Mode,
    expected: u8,
}

impl Receiver {
    pub fn new(mode: Mode) -> Self {
        Self { mode, expected: 0 }
    }

    pub fn on_packet(&mut self, bytes: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        let Some(packet) = parse(bytes) else {
            return (Some(self.reply_to_corrupted()), None);
        };

        // (N)ACK paketteja ei kuitata
        if packet.packet_type != PacketType::Data {
            return (None, None);
        }

        let reply = match self.mode {
            Mode::AckNack | Mode::AckOnly => {
                Some(control(PacketType::Ack, packet.sequence_number))
            }
            Mode::NackOnly => None,
        };

        if packet.sequence_number == self.expected {
            self.expected ^= 1;
            (reply, Some(packet.payload))
        } else {
            (reply, None) // duplikaatti
        }
    }

    fn reply_to_corrupted(&self) -> Vec<u8> {
        match self.mode {
            Mode::AckNack | Mode::NackOnly => control(PacketType::Nack, self.expected),
            Mode::AckOnly => control(PacketType::Ack, self.expected ^ 1),
        }
    }
}