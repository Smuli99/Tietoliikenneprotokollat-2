use server::reliability::packet::{Packet, PacketType};
use server::virtual_socket::{ReceiveResult, VirtualSocket, VirtualSocketConfig};

fn send_through(corrupt_percent: usize, packet: &Packet) -> Vec<u8> {
    let sender = VirtualSocket::new("127.0.0.1:0", VirtualSocketConfig::corrupt_percent_only(0)).unwrap();
    let receiver = VirtualSocket::new("127.0.0.1:0", VirtualSocketConfig::corrupt_percent_only(corrupt_percent)).unwrap();

    let address = receiver.local_addr().unwrap().to_string();
    sender.send_to(&packet.to_bytes(), &address).unwrap();

    let mut buffer = [0u8; 1024];
    match receiver.receive(&mut buffer).unwrap() {
        ReceiveResult::Received(data, _) => data,
        ReceiveResult::Dropped => panic!("packet should not be dropped!"),
    }
}

fn accepted(bytes: &[u8]) -> bool {
    Packet::from_bytes(bytes).is_some_and(|p| p.is_valid())
}

#[test]
fn undamaged_packet_is_accepted() {
    let packet = Packet::new(PacketType::Data, 0, b"hello".to_vec());
    let received = send_through(0, &packet);

    assert!(accepted(&received));
    assert_eq!(Packet::from_bytes(&received).unwrap(), packet);
}

#[test]
fn damaged_packet_is_not_accepted() {
    let packet = Packet::new(PacketType::Data, 1, b"hello".to_vec());

    for _ in 0..50 {
        let received = send_through(100, &packet);
        assert_ne!(received, packet.to_bytes(), "packet should have been damaged");
        assert!(!accepted(&received), "damaged packet was accepted");
    }
}