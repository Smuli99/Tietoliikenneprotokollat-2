use server::reliability::packet::{Packet, PacketType};
use server::reliability::protocol::{Mode, Receiver, Sender};

fn corrupt(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes[2] ^= 1;
    bytes
}

fn control(packet_type: PacketType, seq: u8) -> Vec<u8> {
    Packet::new(packet_type, seq, Vec::new()).to_bytes()
}

fn data(seq: u8, payload: &[u8]) -> Vec<u8> {
    Packet::new(PacketType::Data, seq, payload.to_vec()).to_bytes()
}

fn parse(bytes: &[u8]) -> Packet {
    let packet = Packet::from_bytes(bytes).expect("could not parse packet");
    assert!(packet.is_valid(), "packet has bad crc");
    packet
}

// ------------- Sender ----------------

#[test]
fn first_data_packet_is_valid_and_has_seq_0() {
    let sender = Sender::new(Mode::AckNack);
    let packet = parse(&sender.data_packet(b"hello"));

    assert_eq!(packet.packet_type, PacketType::Data);
    assert_eq!(packet.sequence_number, 0);
    assert_eq!(packet.payload, b"hello");
}

#[test]
fn matching_ack_delivers_and_flips_seq() {
    let mut sender = Sender::new(Mode::AckNack);
    let ack = control(PacketType::Ack, 0);

    assert!(sender.on_reply(Some(ack.as_slice())));
    assert_eq!(parse(&sender.data_packet(b"test")).sequence_number, 1);
}

#[test]
fn nack_does_not_deliver_and_keeps_seq() {
    let mut sender = Sender::new(Mode::AckNack);
    let nack = control(PacketType::Nack, 0);

    assert!(!sender.on_reply(Some(nack.as_slice())));
    assert_eq!(parse(&sender.data_packet(b"test")).sequence_number, 0);
}

#[test]
fn timeout_does_not_deliver() {
    let mut sender = Sender::new(Mode::AckNack);
    assert!(!sender.on_reply(None));
}

#[test]
fn corrupted_ack_does_not_deliver() {
    let mut sender = Sender::new(Mode::AckNack);
    let broken = corrupt(control(PacketType::Ack, 0));

    assert!(!sender.on_reply(Some(broken.as_slice())));
    assert_eq!(parse(&sender.data_packet(b"x")).sequence_number, 0);
}

#[test]
fn ack_with_wrong_seq_does_not_deliver() {
    let mut sender = Sender::new(Mode::AckNack);
    let ack = control(PacketType::Ack, 1);

    assert!(!sender.on_reply(Some(ack.as_slice())));
}

// ------------- Receiver ----------------

#[test]
fn good_packet_is_acked_and_delivered() {
    let mut receiver = Receiver::new(Mode::AckNack);
    let (reply, payload) = receiver.on_packet(&data(0, b"hello"));

    let reply = parse(&reply.unwrap());
    assert_eq!(reply.packet_type, PacketType::Ack);
    assert_eq!(reply.sequence_number, 0);
    assert_eq!(payload, Some(b"hello".to_vec()));
}

#[test]
fn corrupted_packet_gets_nack_with_expected_seq() {
    let mut receiver = Receiver::new(Mode::AckNack);
    let (reply, payload) = receiver.on_packet(&corrupt(data(0, b"hello")));

    let reply = parse(&reply.unwrap());
    assert_eq!(reply.packet_type, PacketType::Nack);
    assert_eq!(reply.sequence_number, 0);
    assert!(payload.is_none());
}

#[test]
fn duplicate_is_acked_but_not_delivered_twice() {
    let mut receiver = Receiver::new(Mode::AckNack);
    receiver.on_packet(&data(0, b"hello"));

    let (reply, payload) = receiver.on_packet(&data(0, b"hello"));
    assert_eq!(parse(&reply.unwrap()).packet_type, PacketType::Ack);
    assert!(payload.is_none());
}

#[test]
fn receiver_ignores_ack_and_nack_packets() {
    let mut receiver = Receiver::new(Mode::AckNack);

    for packet_type in [PacketType::Ack, PacketType::Nack] {
        let (reply, payload) = receiver.on_packet(&control(packet_type, 0));
        assert!(reply.is_none());
        assert!(payload.is_none());
    }
}

//----------- Ack Only ----------------

#[test]
fn ack_only_receiver_acks_previous_seq_when_corrupted() {
    let mut receiver = Receiver::new(Mode::AckOnly);
    let (reply, payload) = receiver.on_packet(&corrupt(data(0, b"hello")));

    let reply = parse(&reply.unwrap());
    assert_eq!(reply.packet_type, PacketType::Ack); // ei koskaan NACK
    assert_eq!(reply.sequence_number, 1);           // expected = 0, joten edellinen oli 1
    assert!(payload.is_none());
}

#[test]
fn ack_only_receiver_acks_last_good_seq_after_a_delivery() {
    let mut receiver = Receiver::new(Mode::AckOnly);
    receiver.on_packet(&data(0, b"one"));

    let (reply, _) = receiver.on_packet(&corrupt(data(1, b"two")));
    let reply = parse(&reply.unwrap());

    assert_eq!(reply.packet_type, PacketType::Ack);
    assert_eq!(reply.sequence_number, 0);
}

#[test]
fn ack_only_sender_treats_old_ack_as_failure() {
    let mut sender = Sender::new(Mode::AckOnly);
    let old_ack = control(PacketType::Ack, 1);

    assert!(!sender.on_reply(Some(old_ack.as_slice())));
    assert_eq!(parse(&sender.data_packet(b"x")).sequence_number, 0);
}

// ---------- Nack Only --------------

#[test]
fn nack_only_receiver_is_silent_for_good_packet() {
    let mut recevicer = Receiver::new(Mode::NackOnly);
    let (reply, payload) = recevicer.on_packet(&data(0, b"hei"));

    assert!(reply.is_none());
    assert_eq!(payload, Some(b"hei".to_vec()));
}

#[test]
fn nack_only_receiver_sends_nack_with_expected_seq_when_corrupted() {
    let mut receiver = Receiver::new(Mode::NackOnly);
    let (reply, payload) = receiver.on_packet(&corrupt(data(0, b"hei")));

    let reply = parse(&reply.unwrap());
    assert_eq!(reply.packet_type, PacketType::Nack);
    assert_eq!(reply.sequence_number, 0);
    assert!(payload.is_none());
}

#[test]
fn nack_only_receiver_discards_duplicate_silently() {
    let mut receiver = Receiver::new(Mode::NackOnly);
    receiver.on_packet(&data(0, b"x"));

    let (reply, payload) = receiver.on_packet(&data(0, b"x"));
    assert!(reply.is_none());
    assert!(payload.is_none());
}

#[test]
fn nack_only_sender_treats_silence_as_success() {
    let mut sender = Sender::new(Mode::NackOnly);

    assert!(sender.on_reply(None));
    assert_eq!(parse(&sender.data_packet(b"x")).sequence_number, 1);
}

#[test]
fn nack_only_sender_retransmits_on_nack() {
    let mut sender = Sender::new(Mode::NackOnly);
    let nack = control(PacketType::Nack, 0);

    assert!(!sender.on_reply(Some(nack.as_slice())));
    assert_eq!(parse(&sender.data_packet(b"x")).sequence_number, 0);
}

#[test]
fn nack_only_sender_treats_corrupted_reply_as_nack() {
    let mut sender = Sender::new(Mode::NackOnly);
    let broken = corrupt(control(PacketType::Nack, 0));

    assert!(!sender.on_reply(Some(broken.as_slice())));
}

// ---------- Lähettäjä + vastaanottaja yhdessä, rikkova kanava välissä ----------

// Rikkoo yhden bitin niistä paketeista (data ja vastaukset yhteensä),
// joiden järjestysnumero on `broken`-listassa.
struct Channel {
    count: usize,
    broken: Vec<usize>,
}

impl Channel {
    fn pass(&mut self, mut bytes: Vec<u8>) -> Vec<u8> {
        if self.broken.contains(&self.count) {
            let byte = self.count % bytes.len();
            bytes[byte] ^= 1 << (self.count % 8);
        }
        self.count += 1;
        bytes
    }
}

fn modes() -> Vec<Mode> {
    vec![Mode::AckNack, Mode::AckOnly, Mode::NackOnly]
}

// Siirtää viestit lähettäjältä vastaanottajalle ja palauttaa sen,
// mitä vastaanottajan sovellus sai.
fn transfer(mode: Mode, messages: &[&str], broken: &[usize]) -> Vec<String> {
    let mut channel = Channel { count: 0, broken: broken.to_vec() };
    let mut sender = Sender::new(mode);
    let mut receiver = Receiver::new(mode);
    let mut received = Vec::new();

    for message in messages {
        let mut delivered = false;

        for _attempt in 0..10 {
            let packet = channel.pass(sender.data_packet(message.as_bytes()));
            let (reply, payload) = receiver.on_packet(&packet);

            if let Some(payload) = payload {
                received.push(String::from_utf8(payload).unwrap());
            }

            let reply = reply.map(|r| channel.pass(r));
            if sender.on_reply(reply.as_deref()) {
                delivered = true;
                break;
            }
        }

        assert!(delivered, "'{message}' was never delivered");
    }

    received
}

const MESSAGES: [&str; 4] = ["one", "two", "three", "four"];

#[test]
fn transfer_works_without_errors() {
    for mode in modes() {
        assert_eq!(transfer(mode, &MESSAGES, &[]), MESSAGES);
    }
}

#[test]
fn any_single_corrupted_packet_is_recovered() {
    for mode in modes() {
        for broken in 0..12 {
            assert_eq!(
                transfer(mode, &MESSAGES, &[broken]),
                MESSAGES,
                "packet #{broken} corrupted"
            );
        }
    }
}

#[test]
fn several_consecutive_errors_are_recovered() {
    assert_eq!(transfer(Mode::AckNack, &MESSAGES, &[0, 1, 2]), MESSAGES);
}

#[test]
fn every_third_packet_corrupted() {
    let broken: Vec<usize> = (0..60).step_by(3).collect();
    assert_eq!(transfer(Mode::AckNack, &MESSAGES, &broken), MESSAGES);
}
