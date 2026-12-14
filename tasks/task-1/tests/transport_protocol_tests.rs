use server::reliability::packet::{Packet, PacketType};
use server::transport::protocol::{Receiver, Sender};

fn control(packet_type: PacketType, seq: u8) -> Vec<u8> {
    Packet::new(packet_type, seq, Vec::new()).to_bytes()
}

fn data(seq: u8, payload: &[u8]) -> Vec<u8> {
    Packet::new(PacketType::Data, seq, payload.to_vec()).to_bytes()
}

fn corrupt(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes[2] ^= 1;
    bytes
}

fn parse(bytes: &[u8]) -> Packet {
    let packet = Packet::from_bytes(bytes).expect("could not parse");
    assert!(packet.is_valid(), "packet has bad CRC");
    packet
}

// ---------- Sender ----------

#[test]
fn first_data_packet_is_valid_and_has_seq_0() {
    let sender = Sender::new();
    let packet = parse(&sender.data_packet(b"hi"));

    assert_eq!(packet.packet_type, PacketType::Data);
    assert_eq!(packet.sequence_number, 0);
    assert_eq!(packet.payload, b"hi");
}

#[test]
fn matching_ack_delivers_and_flips_seq() {
    let mut sender = Sender::new();

    assert!(sender.on_reply(&control(PacketType::Ack, 0)));
    assert_eq!(parse(&sender.data_packet(b"x")).sequence_number, 1);
}

#[test]
fn corrupted_ack_is_ignored() {
    let mut sender = Sender::new();

    assert!(!sender.on_reply(&corrupt(control(PacketType::Ack, 0))));
    assert_eq!(parse(&sender.data_packet(b"x")).sequence_number, 0);
}

#[test]
fn ack_with_wrong_seq_is_ignored() {
    let mut sender = Sender::new();

    assert!(!sender.on_reply(&control(PacketType::Ack, 1)));
    assert_eq!(parse(&sender.data_packet(b"x")).sequence_number, 0);
}

#[test]
fn nack_and_data_are_ignored() {
    let mut sender = Sender::new();

    assert!(!sender.on_reply(&control(PacketType::Nack, 0)));
    assert!(!sender.on_reply(&data(0, b"x")));
}

#[test]
fn garbage_is_ignored() {
    let mut sender = Sender::new();

    assert!(!sender.on_reply(&[]));
    assert!(!sender.on_reply(&[99, 0, 0]));
}

#[test]
fn stale_duplicate_ack_is_ignored() {
    // Ensimmäinen ACK(0) vahvistaa viestin. Viivästynyt toinen ACK(0)
    // saapuu, kun lähettäjä odottaa jo ACK(1):tä.
    let mut sender = Sender::new();

    assert!(sender.on_reply(&control(PacketType::Ack, 0)));
    assert!(!sender.on_reply(&control(PacketType::Ack, 0)));
    assert_eq!(parse(&sender.data_packet(b"x")).sequence_number, 1);
}

// ---------- Receiver ----------

#[test]
fn good_packet_is_acked_and_delivered() {
    let mut receiver = Receiver::new();
    let (reply, payload) = receiver.on_packet(&data(0, b"hello"));

    let reply = parse(&reply.unwrap());
    assert_eq!(reply.packet_type, PacketType::Ack);
    assert_eq!(reply.sequence_number, 0);
    assert_eq!(payload, Some(b"hello".to_vec()));
}

#[test]
fn corrupted_packet_gets_no_reply() {
    let mut receiver = Receiver::new();
    let (reply, payload) = receiver.on_packet(&corrupt(data(0, b"hello")));

    assert!(reply.is_none());
    assert!(payload.is_none());
}

#[test]
fn corrupted_packet_does_not_advance_expected_seq() {
    let mut receiver = Receiver::new();
    receiver.on_packet(&corrupt(data(0, b"hello")));

    let (_, payload) = receiver.on_packet(&data(0, b"hello"));
    assert_eq!(payload, Some(b"hello".to_vec()));
}

#[test]
fn duplicate_is_acked_but_not_delivered_twice() {
    let mut receiver = Receiver::new();
    receiver.on_packet(&data(0, b"hello"));

    let (reply, payload) = receiver.on_packet(&data(0, b"hello"));
    let reply = parse(&reply.unwrap());

    assert_eq!(reply.packet_type, PacketType::Ack);
    assert_eq!(reply.sequence_number, 0);
    assert!(payload.is_none());
}

#[test]
fn receiver_ignores_ack_and_nack_packets() {
    let mut receiver = Receiver::new();

    for packet_type in [PacketType::Ack, PacketType::Nack] {
        let (reply, payload) = receiver.on_packet(&control(packet_type, 0));
        assert!(reply.is_none());
        assert!(payload.is_none());
    }
}

// ---------- Lähettäjä + vastaanottaja yhdessä, kanava rikkoo tai hukkaa paketteja ----------

#[derive(Debug, Clone, Copy)]
enum Fate {
    Ok,
    Corrupt,
    Lose,
}

// Jokainen kanavaan lähetetty paketti (data tai vastaus) kuluttaa listalta
// yhden kohtalon. Kun lista loppuu, paketit kulkevat ehjinä.
struct Channel {
    fates: Vec<Fate>,
    used: usize,
}

impl Channel {
    fn new(fates: Vec<Fate>) -> Self {
        Self { fates, used: 0 }
    }

    fn pass(&mut self, bytes: Vec<u8>) -> Option<Vec<u8>> {
        let fate = self.fates.get(self.used).copied().unwrap_or(Fate::Ok);
        self.used += 1;

        match fate {
            Fate::Ok => Some(bytes),
            Fate::Corrupt => Some(corrupt(bytes)),
            Fate::Lose => None,
        }
    }
}

// Siirtää viestit ja palauttaa sen, mitä vastaanottajan sovellus sai.
// Jos jokin pudotettu paketti tarkoittaisi odotusta, `continue` kuvaa aikakatkaisua:
// lähettäjä ei saa mitään, aika loppuu ja se lähettää uudelleen.
fn transfer(messages: &[&str], fates: Vec<Fate>) -> Vec<String> {
    let mut channel = Channel::new(fates);
    let mut sender = Sender::new();
    let mut receiver = Receiver::new();
    let mut received = Vec::new();

    for message in messages {
        let mut delivered = false;

        for _attempt in 0..20 {
            let packet = sender.data_packet(message.as_bytes());

            let Some(arrived) = channel.pass(packet) else { continue };
            let (reply, payload) = receiver.on_packet(&arrived);

            if let Some(payload) = payload {
                received.push(String::from_utf8(payload).unwrap());
            }

            let Some(reply) = reply else { continue };
            let Some(reply) = channel.pass(reply) else { continue };

            if sender.on_reply(&reply) {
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
    assert_eq!(transfer(&MESSAGES, vec![]), MESSAGES);
}

#[test]
fn any_single_corrupted_or_lost_packet_is_recovered() {
    // Rikkoo tai hukkaa vuorollaan jokaisen paketin: datan ja vastaukset.
    for position in 0..12 {
        for fate in [Fate::Corrupt, Fate::Lose] {
            let mut fates = vec![Fate::Ok; 12];
            fates[position] = fate;

            assert_eq!(
                transfer(&MESSAGES, fates),
                MESSAGES,
                "packet #{position}: {fate:?}"
            );
        }
    }
}

#[test]
fn several_consecutive_faults_are_recovered() {
    let fates = vec![Fate::Lose, Fate::Corrupt, Fate::Lose, Fate::Corrupt, Fate::Lose];
    assert_eq!(transfer(&MESSAGES, fates), MESSAGES);
}

#[test]
fn lost_ack_does_not_deliver_the_message_twice() {
    // Data (#0) menee läpi, ACK (#1) katoaa. Lähettäjä lähettää uudelleen,
    // ja vastaanottajan pitää tunnistaa kaksoiskappale.
    let fates = vec![Fate::Ok, Fate::Lose];
    assert_eq!(transfer(&["only"], fates), ["only"]);
}

#[test]
fn repeating_pattern_of_faults() {
    // Hukkuu, ehjä, rikkoutuu, ehjä, ehjä: kahden ehjän pariton jakso
    // päästää ennen pitkää sekä datan että ACKin läpi.
    let pattern = [Fate::Lose, Fate::Ok, Fate::Corrupt, Fate::Ok, Fate::Ok];
    let fates: Vec<Fate> = (0..80).map(|i| pattern[i % pattern.len()]).collect();

    assert_eq!(transfer(&MESSAGES, fates), MESSAGES);
}