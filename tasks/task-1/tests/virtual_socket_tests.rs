use std::io::ErrorKind;
use std::time::{Duration, Instant};
use server::virtual_socket::{ReceiveResult, VirtualSocket, VirtualSocketConfig};

fn config(
    drop_percent: usize,
    corrupt_percent: usize,
    delay_percent: usize,
    min_delay_ms: usize,
    max_delay_ms: usize
) -> VirtualSocketConfig {
    VirtualSocketConfig {
        drop_percent,
        corrupt_percent,
        delay_percent,
        min_delay_ms,
        max_delay_ms
    }
}

fn pair(receiver_config: VirtualSocketConfig) -> (VirtualSocket, VirtualSocket, String) {
    let sender = VirtualSocket::new("127.0.0.1:0", config(0, 0, 0, 0, 0)).unwrap();
    let receiver = VirtualSocket::new("127.0.0.1:0", receiver_config).unwrap();
    let address = receiver.local_addr().unwrap().to_string();
    (sender, receiver, address)
}

#[test]
fn passes_data_unchanged_without_errors() {
    let (sender, receiver, address) = pair(config(0, 0, 0, 0, 0));
    sender.send_to(b"hello", &address).unwrap();

    let mut buffer = [0u8; 1024];
    match receiver.receive(&mut buffer).unwrap() {
        ReceiveResult::Received(data, _) => assert_eq!(data, b"hello"),
        ReceiveResult::Dropped => panic!("Packet should not be dropped!"),
    }
}

#[test]
fn drops_packet_when_drop_percent_is_100() {
    let (sender, receiver, address) = pair(config(100, 0, 0, 0, 0));
    sender.send_to(b"hello", &address).unwrap();

    let mut buffer = [0u8; 1024];
    assert!(matches!(receiver.receive(&mut buffer).unwrap(), ReceiveResult::Dropped));
}

#[test]
fn flips_exactly_one_bit_when_corrupt_percent_is_100() {
    let original = b"hello";

    for _ in 0..50 {
        let (sender, receiver, address) = pair(config(0, 100, 0, 0, 0));
        sender.send_to(original, &address).unwrap();

        let mut buffer = [0u8; 1024];
        let ReceiveResult::Received(data, _) = receiver.receive(&mut buffer).unwrap() else {
            panic!("packet should not be dropped!");
        };

        assert_eq!(data.len(), original.len());
        let different_bits: u32 = data
            .iter()
            .zip(original.iter())
            .map(|(a, b)| (a ^ b).count_ones())
            .sum();

        assert_eq!(different_bits, 1);
    }
}

#[test]
fn delays_packet_when_delay_percent_is_100() {
    let (sender, receiver, address) = pair(config(0, 0, 100, 100, 100));
    sender.send_to(b"hello", &address).unwrap();

    let start = Instant::now();
    let mut buffer = [0u8; 1024];
    receiver.receive(&mut buffer).unwrap();

    assert!(start.elapsed() >= Duration::from_millis(100));
}

#[test]
fn does_not_delay_packet_when_delay_percent_is_0() {
    let (sender, receiver, address) = pair(config(0, 0, 0, 100, 100));
    sender.send_to(b"hello", &address).unwrap();

    let start = Instant::now();
    let mut buffer = [0u8; 1024];
    receiver.receive(&mut buffer).unwrap();

    assert!(start.elapsed() < Duration::from_millis(100));
}

#[test]
fn receive_times_out_when_nothing_arrives() {
    let (_sender, receiver, _address) = pair(config(0, 0, 0, 0, 0));
    receiver.set_read_timeout(Some(Duration::from_millis(100))).unwrap();

    let mut buffer = [0u8; 1024];
    let error = receiver.receive(&mut buffer).err().expect("should time out");
    assert!(matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut));
}