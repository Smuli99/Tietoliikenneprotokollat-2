use crate::reliability::checksum::calculate_crc8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PacketType {
    Data,
    Ack,
    Nack,
}

impl PacketType {
    pub fn to_byte(self) -> u8 {
        match self {
            PacketType::Data => 0,
            PacketType::Ack => 1,
            PacketType::Nack => 2,
        }
    }

    pub fn from_byte(byte: u8) -> Option<PacketType> {
        match byte {
            0 => Some(PacketType::Data),
            1 => Some(PacketType::Ack),
            2 => Some(PacketType::Nack),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Packet {
    pub packet_type: PacketType,
    pub sequence_number: u8,
    pub payload: Vec<u8>,
    pub checksum: u8,
}

impl Packet {
    pub fn new(packet_type: PacketType, sequence_number: u8, payload: Vec<u8>) -> Self {
        let checksum = Self::calculate_checksum(packet_type, sequence_number, &payload);
        Self { packet_type, sequence_number, payload, checksum }
    }

    pub fn is_valid(&self) -> bool {
        let calculated_checksum = Self::calculate_checksum(self.packet_type, self.sequence_number, &self.payload);
        self.checksum == calculated_checksum
    }

    fn calculate_checksum(packet_type: PacketType, sequence_number: u8, payload: &[u8]) -> u8 {
        let mut data = Vec::new();

        data.push(packet_type.to_byte());
        data.push(sequence_number);
        data.extend_from_slice(payload);

        calculate_crc8(&data)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();

        bytes.push(self.packet_type.to_byte());
        bytes.push(self.sequence_number);
        bytes.extend_from_slice(&self.payload);
        bytes.push(self.checksum);

        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 3 { return None; }

        let packet_type = PacketType::from_byte(bytes[0])?;
        let sequence_number = bytes[1];
        let payload = bytes[2..bytes.len() - 1].to_vec();
        let checksum = bytes[bytes.len() - 1];

        Some(Self { packet_type, sequence_number, payload, checksum})
    }
}
