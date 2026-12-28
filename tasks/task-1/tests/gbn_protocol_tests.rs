use server::gbn::protocol::{Receiver, Sender};
use server::reliability::packet::{Packet, PacketType};

fn control(packet_type: PacketType, seq: u8) -> Vec<u8> {
    Packet::new(packet_type, seq, Vec::new()).to_bytes()
}

fn ack(seq: u8) -> Vec<u8> {
    control(PacketType::Ack, seq)
}

fn data(seq: u8, payload: &[u8]) -> Vec<u8> {
    Packet::new(PacketType::Data, seq, payload.to_vec()).to_bytes()
}

/// Kääntää yhden bitin kolmannesta tavusta (datassa payload, ohjauspaketissa CRC).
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
fn window_limits_the_number_of_unacknowledged_packets() {
    let mut sender = Sender::new(3);

    for expected_seq in 0..3u8 {
        let packet = parse(&sender.send(b"x").expect("window should have room"));
        assert_eq!(packet.packet_type, PacketType::Data);
        assert_eq!(packet.sequence_number, expected_seq);
    }

    assert!(sender.send(b"x").is_none(), "window is full");
    assert_eq!(sender.in_flight(), 3);
}

#[test]
fn ack_slides_the_window() {
    let mut sender = Sender::new(3);
    for _ in 0..3 {
        sender.send(b"x").unwrap();
    }

    assert!(sender.on_ack(&ack(0)));
    assert_eq!(sender.in_flight(), 2);

    let packet = parse(&sender.send(b"y").expect("room after the ACK"));
    assert_eq!(packet.sequence_number, 3);
}

#[test]
fn ack_is_cumulative() {
    let mut sender = Sender::new(4);
    for _ in 0..3 {
        sender.send(b"x").unwrap();
    }

    // ACK(2) kuittaa paketit 0, 1 ja 2 kerralla.
    assert!(sender.on_ack(&ack(2)));
    assert_eq!(sender.in_flight(), 0);
}

#[test]
fn old_or_duplicate_ack_is_ignored() {
    let mut sender = Sender::new(4);
    for _ in 0..4 {
        sender.send(b"x").unwrap();
    }

    assert!(sender.on_ack(&ack(1))); // paketit 0 ja 1
    assert_eq!(sender.in_flight(), 2);

    assert!(!sender.on_ack(&ack(0)));
    assert!(!sender.on_ack(&ack(1)));
    assert_eq!(sender.in_flight(), 2);
}

#[test]
fn ack_for_a_packet_that_was_never_sent_is_ignored() {
    let mut sender = Sender::new(4);
    for _ in 0..3 {
        sender.send(b"x").unwrap();
    }

    assert!(!sender.on_ack(&ack(3)));
    assert!(!sender.on_ack(&ack(200)));
    assert_eq!(sender.in_flight(), 3);
}

#[test]
fn corrupted_nack_data_and_garbage_are_ignored() {
    let mut sender = Sender::new(4);
    sender.send(b"x").unwrap();
    sender.send(b"x").unwrap();

    assert!(!sender.on_ack(&corrupt(ack(0))));
    assert!(!sender.on_ack(&control(PacketType::Nack, 0)));
    assert!(!sender.on_ack(&data(0, b"x")));
    assert!(!sender.on_ack(&[]));
    assert!(!sender.on_ack(&[99, 0, 0]));
    assert_eq!(sender.in_flight(), 2);
}

#[test]
fn timeout_returns_all_outstanding_packets_in_order() {
    let mut sender = Sender::new(4);
    let first = sender.send(b"a").unwrap();
    let second = sender.send(b"b").unwrap();

    assert_eq!(sender.on_timeout(), vec![first.clone(), second.clone()]);
    // Aikakatkaisu ei muuta tilaa: sama lista tulee uudelleen.
    assert_eq!(sender.on_timeout(), vec![first, second]);
}

#[test]
fn timeout_returns_only_unacknowledged_packets() {
    let mut sender = Sender::new(4);
    let _first = sender.send(b"a").unwrap();
    let second = sender.send(b"b").unwrap();
    let third = sender.send(b"c").unwrap();

    sender.on_ack(&ack(0));

    assert_eq!(sender.on_timeout(), vec![second, third]);
}

#[test]
fn timeout_with_nothing_outstanding_returns_nothing() {
    let sender = Sender::new(3);
    assert!(sender.on_timeout().is_empty());
}

#[test]
fn sequence_numbers_wrap_around_after_255() {
    let mut sender = Sender::new(4);

    for i in 0..600u32 {
        let packet = parse(&sender.send(&[i as u8]).expect("window has room"));
        assert_eq!(packet.sequence_number, (i % 256) as u8, "packet #{i}");
        assert!(sender.on_ack(&ack(packet.sequence_number)), "ACK for packet #{i}");
    }
}

#[test]
fn cumulative_ack_works_across_the_wrap_point() {
    let mut sender = Sender::new(4);

    // Kuittaa 254 ensimmäistä pakettia (seq 0..=253).
    for i in 0..254u32 {
        sender.send(b"x").unwrap();
        assert!(sender.on_ack(&ack(i as u8)));
    }

    // Kuljetuksessa: seq 254, 255, 0, 1.
    for _ in 0..4 {
        sender.send(b"x").unwrap();
    }

    // ACK(0) kuittaa paketit 254, 255 ja 0. Jäljelle jää vain seq 1.
    assert!(sender.on_ack(&ack(0)));
    assert_eq!(sender.in_flight(), 1);
}

#[test]
#[should_panic]
fn zero_window_is_rejected() {
    let _ = Sender::new(0);
}

#[test]
#[should_panic]
fn window_as_large_as_the_sequence_space_is_rejected() {
    // GBN vaatii ikkunan olevan pienempi kuin järjestysnumeroavaruus (256).
    let _ = Sender::new(256);
}

// ---------- Receiver ----------

#[test]
fn in_order_packets_are_delivered_and_acked() {
    let mut receiver = Receiver::new();

    for seq in 0..3u8 {
        let (reply, payload) = receiver.on_packet(&data(seq, &[seq]));

        let reply = parse(&reply.expect("every in-order packet is ACKed"));
        assert_eq!(reply.packet_type, PacketType::Ack);
        assert_eq!(reply.sequence_number, seq);
        assert_eq!(payload, Some(vec![seq]));
    }
}

#[test]
fn out_of_order_packet_is_discarded_and_the_last_in_order_is_acked() {
    let mut receiver = Receiver::new();
    receiver.on_packet(&data(0, b"a"));

    // Paketti 1 puuttuu, paketti 2 saapuu liian aikaisin.
    let (reply, payload) = receiver.on_packet(&data(2, b"c"));
    let reply = parse(&reply.unwrap());
    assert_eq!(reply.packet_type, PacketType::Ack);
    assert_eq!(reply.sequence_number, 0);
    assert!(payload.is_none());

    // Puuttuva paketti saapuu.
    let (_, payload) = receiver.on_packet(&data(1, b"b"));
    assert_eq!(payload, Some(b"b".to_vec()));

    // Hylätty paketti 2 on lähetettävä uudelleen, ja nyt se kelpaa.
    let (_, payload) = receiver.on_packet(&data(2, b"c"));
    assert_eq!(payload, Some(b"c".to_vec()));
}

#[test]
fn out_of_order_packet_before_anything_is_delivered_gets_no_reply() {
    let mut receiver = Receiver::new();

    assert_eq!(receiver.on_packet(&data(1, b"x")), (None, None));
}

#[test]
fn duplicate_of_a_delivered_packet_is_reacked_but_not_delivered_again() {
    let mut receiver = Receiver::new();
    receiver.on_packet(&data(0, b"a"));
    receiver.on_packet(&data(1, b"b"));

    // Lähettäjä ei saanut ACK(1):tä ja lähettää paketin 1 uudelleen.
    let (reply, payload) = receiver.on_packet(&data(1, b"b"));
    assert_eq!(parse(&reply.unwrap()).sequence_number, 1);
    assert!(payload.is_none());

    // Vanhempi kaksoiskappale saa saman vastauksen: viimeisin järjestyksessä tullut.
    let (reply, payload) = receiver.on_packet(&data(0, b"a"));
    assert_eq!(parse(&reply.unwrap()).sequence_number, 1);
    assert!(payload.is_none());
}

#[test]
fn corrupted_packet_gets_no_reply_and_does_not_advance() {
    let mut receiver = Receiver::new();

    assert_eq!(receiver.on_packet(&corrupt(data(0, b"hello"))), (None, None));

    let (_, payload) = receiver.on_packet(&data(0, b"hello"));
    assert_eq!(payload, Some(b"hello".to_vec()));
}

#[test]
fn receiver_ignores_ack_and_nack_packets() {
    let mut receiver = Receiver::new();

    for packet_type in [PacketType::Ack, PacketType::Nack] {
        assert_eq!(receiver.on_packet(&control(packet_type, 0)), (None, None));
    }
}

#[test]
fn receiver_handles_sequence_number_wrap_around() {
    let mut receiver = Receiver::new();

    for i in 0..600u32 {
        let seq = (i % 256) as u8;
        let text = i.to_string();
        let (reply, payload) = receiver.on_packet(&data(seq, text.as_bytes()));

        assert_eq!(parse(&reply.unwrap()).sequence_number, seq, "packet #{i}");
        assert_eq!(payload, Some(text.into_bytes()), "packet #{i}");
    }
}

// ---------- Lähettäjä + vastaanottaja yhdessä, kanava rikkoo tai hukkaa paketteja ----------

#[derive(Debug, Clone, Copy)]
enum Fate {
    Ok,
    Corrupt,
    Lose,
}

/// Jokainen kanavaan lähetetty paketti (data tai vastaus) kuluttaa listalta
/// yhden kohtalon. Kun lista loppuu, paketit kulkevat ehjinä.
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

/// Aikaa ei mallinneta, vaan siirto etenee kierros kerrallaan:
///
/// 1. Lähettäjä lähettää uudelleen kaikki kuittaamattomat paketit (kuin aikakatkaisun
///    jälkeen) ja täyttää sen jälkeen ikkunan uusilla paketeilla.
/// 2. Jokainen paketti kulkee kanavan, vastaanottajan ja takaisin kanavan läpi.
///
/// Palauttaa vastaanottajan sovellukselle antamat viestit ja kierrosten määrän.
fn transfer(window: usize, messages: &[String], fates: Vec<Fate>) -> (Vec<String>, usize) {
    let mut channel = Channel::new(fates);
    let mut sender = Sender::new(window);
    let mut receiver = Receiver::new();
    let mut received = Vec::new();
    let mut next_message = 0;
    let mut rounds = 0;

    loop {
        let mut packets = sender.on_timeout();

        while next_message < messages.len() {
            match sender.send(messages[next_message].as_bytes()) {
                Some(packet) => {
                    packets.push(packet);
                    next_message += 1;
                }
                None => break,
            }
        }

        if packets.is_empty() {
            break; // kaikki lähetetty ja kuitattu
        }

        for packet in packets {
            let Some(arrived) = channel.pass(packet) else { continue };
            let (reply, payload) = receiver.on_packet(&arrived);

            if let Some(payload) = payload {
                received.push(String::from_utf8(payload).unwrap());
            }

            if let Some(reply) = reply {
                if let Some(reply) = channel.pass(reply) {
                    sender.on_ack(&reply);
                }
            }
        }

        rounds += 1;
        assert!(rounds < 10_000, "transfer does not make progress");
    }

    (received, rounds)
}

fn numbered(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("message {i}")).collect()
}

/// Toistettava "satunnaisuus" ilman ulkoisia kirjastoja: 30 % paketeista on viallisia.
fn pseudo_random_fates(seed: u64, count: usize) -> Vec<Fate> {
    let mut state = seed;

    (0..count)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);

            match (state >> 33) % 10 {
                0 | 1 => Fate::Lose,
                2 => Fate::Corrupt,
                _ => Fate::Ok,
            }
        })
        .collect()
}

#[test]
fn transfer_works_without_errors() {
    let messages = numbered(12);
    let (received, _) = transfer(4, &messages, vec![]);

    assert_eq!(received, messages);
}

#[test]
fn pipelining_needs_far_fewer_rounds_than_stop_and_wait() {
    let messages = numbered(12);

    let (received, gbn_rounds) = transfer(4, &messages, vec![]);
    assert_eq!(received, messages);
    assert_eq!(gbn_rounds, 3); // 12 viestiä / ikkuna 4

    // Ikkuna 1 on stop-and-wait.
    let (_, stop_and_wait_rounds) = transfer(1, &messages, vec![]);
    assert_eq!(stop_and_wait_rounds, 12);
}

#[test]
fn lost_first_packet_makes_the_receiver_discard_the_following_ones() {
    // Paketti 0 katoaa. Paketit 1 ja 2 saapuvat väärässä järjestyksessä ja hylätään.
    // Seuraavalla kierroksella kaikki kolme lähetetään uudelleen (go back N).
    let messages = numbered(3);
    let (received, rounds) = transfer(3, &messages, vec![Fate::Lose]);

    assert_eq!(received, messages);
    assert_eq!(rounds, 2);
}

#[test]
fn lost_ack_is_covered_by_the_next_cumulative_ack() {
    // ACK(0) katoaa, mutta ACK(1) kuittaa molemmat paketit. Uudelleenlähetystä ei tarvita.
    let messages = numbered(2);
    let (received, rounds) = transfer(2, &messages, vec![Fate::Ok, Fate::Lose]);

    assert_eq!(received, messages);
    assert_eq!(rounds, 1);
}

#[test]
fn any_single_corrupted_or_lost_packet_is_recovered() {
    let messages = numbered(10);

    // 10 datapakettia + 10 ACKia = vähintään 20 kanavan läpi kulkevaa pakettia.
    for position in 0..20 {
        for fate in [Fate::Corrupt, Fate::Lose] {
            let mut fates = vec![Fate::Ok; 20];
            fates[position] = fate;

            let (received, _) = transfer(4, &messages, fates);
            assert_eq!(received, messages, "packet #{position}: {fate:?}");
        }
    }
}

#[test]
fn several_consecutive_faults_are_recovered() {
    let messages = numbered(10);
    let fates = vec![Fate::Lose, Fate::Corrupt, Fate::Lose, Fate::Corrupt, Fate::Lose];

    let (received, _) = transfer(4, &messages, fates);
    assert_eq!(received, messages);
}

#[test]
fn random_faults_over_the_sequence_number_wrap_point() {
    // 300 viestiä ylittää järjestysnumeroiden 256:n rajan.
    let messages = numbered(300);

    for seed in 0..20 {
        let fates = pseudo_random_fates(seed, 20_000);
        let (received, _) = transfer(5, &messages, fates);

        assert_eq!(received, messages, "seed {seed}");
    }
}