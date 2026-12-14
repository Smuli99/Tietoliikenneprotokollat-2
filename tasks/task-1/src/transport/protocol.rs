use crate::reliability::packet::{Packet, PacketType};

fn parse(bytes: &[u8]) -> Option<Packet> {
    Packet::from_bytes(bytes).filter(|packet| packet.is_valid())
}

fn control(packet_type: PacketType, seq: u8) -> Vec<u8> {
    Packet::new(packet_type, seq, Vec::new()).to_bytes()
}

pub struct Sender {
    seq: u8,
}

impl Sender {
    pub fn new() -> Self { Self { seq: 0 } }

    pub fn data_packet(&self, data: &[u8]) -> Vec<u8> {
        Packet::new(PacketType::Data, self.seq, data.to_vec()).to_bytes()
    }

    pub fn on_reply(&mut self, reply: &[u8]) -> bool {
        let delivered = matches!(
            parse(reply),
            Some(packet)
                if packet.packet_type == PacketType::Ack
                    && packet.sequence_number == self.seq
        );

        if delivered {
            self.seq ^= 1;
        }

        delivered
    }
}

pub struct Receiver {
    expected: u8,
}

impl Receiver {
    pub fn new() -> Self { Self { expected: 0 } }

     pub fn on_packet(&mut self, bytes: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
         let Some(packet) = parse(bytes) else {
             return (None, None)
         };

         if packet.packet_type != PacketType::Data {
             return (None, None)
         };

         let reply = Some(control(PacketType::Ack, packet.sequence_number));

         if packet.sequence_number == self.expected {
             self.expected ^= 1;
             (reply, Some(packet.payload))
         } else {
             // duplicate
             (reply, None)
         }
     }
}