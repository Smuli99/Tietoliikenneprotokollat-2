use server::reliability::checksum::calculate_crc8;
use server::reliability::packet::{Packet, PacketType};

#[test]
fn new_packet_is_valid() {
    let packet = Packet::new(PacketType::Data, 0, b"hello".to_vec());
    assert!(packet.is_valid());
}

#[test]
fn to_bytes_follows_the_frame_format() {
    let bytes = Packet::new(PacketType::Data, 1, b"hello".to_vec()).to_bytes();
    let len = bytes.len();

    assert_eq!(bytes[0], 0);                                        // type: Data
    assert_eq!(bytes[1], 1);                                        // seq
    assert_eq!(&bytes[2..len - 1], b"hello");                       // payload
    assert_eq!(bytes[len - 1], calculate_crc8(&bytes[..len - 1]));  // crc
}

#[test]
fn packet_survives_round_trip() {
    let packet = Packet::new(PacketType::Data, 0, b"hello".to_vec());
    let decoded = Packet::from_bytes(&packet.to_bytes()).unwrap();

    assert_eq!(decoded, packet);
    assert!(decoded.is_valid());
}

#[test]
fn control_packets_with_empty_payload_work() {
    for packet_type in [PacketType::Ack, PacketType::Nack] {
        let packet = Packet::new(packet_type, 1, Vec::new());
        let bytes = packet.to_bytes();

        assert_eq!(bytes.len(), 3);
        assert_eq!(Packet::from_bytes(&bytes), Some(packet));
    }
}

#[test]
fn from_bytes_rejects_too_short_input() {
    assert!(Packet::from_bytes(&[]).is_none());
    assert!(Packet::from_bytes(&[0]).is_none());
    assert!(Packet::from_bytes(&[0, 0]).is_none());
}

#[test]
fn from_bytes_rejects_unknown_packet_type() {
    let mut bytes = Packet::new(PacketType::Data, 0, b"x".to_vec()).to_bytes();
    bytes[0] = 99;

    assert!(Packet::from_bytes(&bytes).is_none());
}

#[test]
fn tampered_payload_makes_packet_invalid() {
    let mut packet = Packet::new(PacketType::Data, 0, b"hello".to_vec());
    packet.payload[0] ^= 1;

    assert!(!packet.is_valid());
}

#[test]
fn every_single_bit_error_is_detected() {
    let bytes = Packet::new(PacketType::Data, 0, b"hello".to_vec()).to_bytes();

    for byte in 0..bytes.len() {
        for bit in 0..8 {
            let mut broken = bytes.clone();
            broken[byte] ^= 1 << bit;

            // Rikkinäinen paketti ei saa mennä läpi: joko sitä ei voi jäsentää,
            // tai CRC ei täsmää.
            let accepted = Packet::from_bytes(&broken).is_some_and(|p| p.is_valid());
            assert!(!accepted, "bit error at byte {byte}, bit {bit} was not detected");
        }
    }
}

