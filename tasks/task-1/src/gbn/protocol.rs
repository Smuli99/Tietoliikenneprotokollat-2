use std::collections::VecDeque;
use crate::reliability::packet::{Packet, PacketType};

const SEQ_SPACE: u64 = 256;

fn parse(bytes: &[u8]) -> Option<Packet> {
    Packet::from_bytes(bytes).filter(|packet| packet.is_valid())
}

fn control(packet_type: PacketType, seq: u8) -> Vec<u8> {
    Packet::new(packet_type, seq, Vec::new()).to_bytes()
}

pub struct Sender {
    window: usize,
    base: u64,                      // vanhimman paketin indeksi
    next: u64,                      // seuraavan paketin indeksi
    outstanding: VecDeque<Vec<u8>>  // kuittaamattomien pakettien tavut
}

impl Sender {
    pub fn new(window: usize) -> Self {
        assert!((1..=255).contains(&window), "window must be between 1 and 255, got {window}");
        Self { window, base: 0, next: 0, outstanding: VecDeque::new() }
    }

    // Tekee datapaketin ja lisää sen ikkunaan, palauttaa None, jos ikkuna täynnä
    pub fn send(&mut self, data: &[u8]) -> Option<Vec<u8>> {
        if self.outstanding.len() >= self.window {
            return None;
        }

        let seq = (self.next % SEQ_SPACE) as u8;
        let packet = Packet::new(PacketType::Data, seq, data.to_vec()).to_bytes();

        self.outstanding.push_back(packet.clone());
        self.next += 1;

        Some(packet)
    }

    pub fn on_ack(&mut self, bytes: &[u8]) -> bool {
        let Some(packet) = parse(bytes) else {
            return false;
        };

        if packet.packet_type != PacketType::Ack {
            return false;
        }

        let offset =
            (packet.sequence_number as u64 + SEQ_SPACE - self.base % SEQ_SPACE) % SEQ_SPACE;

        if offset >= self.outstanding.len() as u64 {
            return false;
        }

        let acknowledged = offset + 1;
        self.outstanding.drain(..acknowledged as usize);
        self.base += acknowledged;

        true
    }

    pub fn on_timeout(&self) -> Vec<Vec<u8>> {
        self.outstanding.iter().cloned().collect()
    }

    pub fn in_flight(&self) -> usize {
        self.outstanding.len()
    }
}

#[derive(Default)]
pub struct Receiver {
    delivered: u64,
}

impl Receiver {
    pub fn new() -> Self {
        Self::default()
    }

    // Palauttaa (vastaus lähettäjälle, data sovellukselle).
    pub fn on_packet(&mut self, bytes: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        let Some(packet) = parse(bytes) else {
            return (None, None);
        };

        if packet.packet_type != PacketType::Data {
            return (None, None);
        }

        let expected = (self.delivered % SEQ_SPACE) as u8;

        if packet.sequence_number == expected {
            self.delivered += 1;
            return (
                Some(control(PacketType::Ack, packet.sequence_number)),
                Some(packet.payload)
            );
        }

        if self.delivered == 0 {
            return (None, None);
        }

        let last_in_order = ((self.delivered - 1) % SEQ_SPACE) as u8;
        (Some(control(PacketType::Ack, last_in_order)), None)
    }
}