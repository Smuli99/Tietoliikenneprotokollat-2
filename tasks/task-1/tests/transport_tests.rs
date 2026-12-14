use server::reliability::packet::{Packet, PacketType};
use server::transport::Transport;
use server::virtual_socket::VirtualSocketConfig;
use std::io::ErrorKind;
use std::net::UdpSocket;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Ei virheitä lainkaan.
fn clean() -> VirtualSocketConfig {
    VirtualSocketConfig::corrupt_percent_only(0)
}

/// Kaikki kolme virhettä päällä. Viiveen yläraja (50 ms) on selvästi
/// pienempi kuin aikakatkaisu (300 ms), jotta turhia uudelleenlähetyksiä on vähän.
fn faulty() -> VirtualSocketConfig {
    VirtualSocketConfig {
        drop_percent: 20,
        corrupt_percent: 20,
        delay_percent: 50,
        min_delay_ms: 0,
        max_delay_ms: 50,
    }
}

/// Käynnistää vastaanottajan taustasäikeeseen. Palauttaa sen osoitteen ja kanavan,
/// jota pitkin sovellukselle annetut viestit tulevat.
///
/// Säiettä ei liitetä (join) tarkoituksella: sen pitää pysyä hengissä vastaamaan
/// uudelleenlähetyksiin, ja se päättyy testiprosessin mukana.
fn start_receiver(config: VirtualSocketConfig) -> (String, mpsc::Receiver<String>) {
    let mut receiver =
        Transport::new("127.0.0.1:0", config, Duration::from_millis(300)).unwrap();
    let address = receiver.local_addr().unwrap().to_string();
    let (tx, rx) = mpsc::channel();

    thread::spawn(move || loop {
        if let Some(data) = receiver.receive_reliably().unwrap() {
            if tx.send(String::from_utf8(data).unwrap()).is_err() {
                break;
            }
        }
    });

    (address, rx)
}

fn send_all_and_collect(
    sender_config: VirtualSocketConfig,
    receiver_config: VirtualSocketConfig,
    messages: &[&str],
) -> Vec<String> {
    let (address, rx) = start_receiver(receiver_config);
    let mut sender =
        Transport::new("127.0.0.1:0", sender_config, Duration::from_millis(300)).unwrap();

    for message in messages {
        sender
            .send_reliably(message.as_bytes(), &address)
            .unwrap_or_else(|e| panic!("sending '{message}' failed: {e}"));
    }

    let received: Vec<String> = (0..messages.len())
        .map(|_| {
            rx.recv_timeout(Duration::from_secs(10))
                .expect("a message never arrived")
        })
        .collect();

    // Anna mahdollisille kaksoiskappaleille aikaa saapua.
    thread::sleep(Duration::from_millis(300));
    assert!(rx.try_recv().is_err(), "a duplicate was delivered");

    received
}

#[test]
fn works_without_errors() {
    let messages = ["one", "two", "three", "four"];
    assert_eq!(send_all_and_collect(clean(), clean(), &messages), messages);
}

#[test]
fn all_messages_arrive_once_and_in_order_with_drops_delays_and_bit_errors() {
    // 20 % pudotus, 20 % bittivirhe ja viive molempiin suuntiin.
    // Todennäköisyys, että yksi viesti kuluttaa kaikki 20 yritystä, on noin 0,003 %.
    let messages = ["one", "two", "three", "four", "five", "six", "seven", "eight"];
    assert_eq!(send_all_and_collect(faulty(), faulty(), &messages), messages);
}

#[test]
fn retransmissions_are_not_delivered_to_the_application_twice() {
    // Lähettäjä ei kuule koskaan mitään (kaikki vastaukset pudotetaan), joten se
    // lähettää saman paketin uudelleen ja uudelleen. Vastaanottajan sovellus saa
    // viestin silti vain kerran.
    let deaf = VirtualSocketConfig { drop_percent: 100, ..clean() };

    let (address, rx) = start_receiver(clean());
    let mut sender = Transport::new("127.0.0.1:0", deaf, Duration::from_millis(20)).unwrap();

    let error = sender
        .send_reliably(b"once", &address)
        .expect_err("nobody can confirm the delivery");
    assert_eq!(error.kind(), ErrorKind::TimedOut);

    assert_eq!(rx.recv_timeout(Duration::from_secs(1)).unwrap(), "once");
    thread::sleep(Duration::from_millis(300));
    assert!(rx.try_recv().is_err(), "a retransmission was delivered twice");
}

#[test]
fn wrong_acks_do_not_extend_the_timeout() {
    // Väärä vastaanottaja, joka tulvittaa lähettäjää ACKeilla väärällä
    // järjestysnumerolla (lähettäjä odottaa numeroa 0). Jos ajastin nollautuisi
    // jokaisesta vastaanotetusta paketista, lähettäjä ei lähettäisi uudelleen
    // 20 sekuntiin. Absoluuttisella takarajalla yritykset kuluvat loppuun
    // noin 20 x 25 ms = 500 ms:ssa.
    let fake = UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = fake.local_addr().unwrap().to_string();

    thread::spawn(move || {
        let mut buffer = [0u8; 1024];
        loop {
            let (_, from) = fake.recv_from(&mut buffer).unwrap();
            let wrong_ack = Packet::new(PacketType::Ack, 1, Vec::new()).to_bytes();

            for _ in 0..100 {
                let _ = fake.send_to(&wrong_ack, from);
                thread::sleep(Duration::from_millis(10));
            }
        }
    });

    let mut sender = Transport::new("127.0.0.1:0", clean(), Duration::from_millis(25)).unwrap();

    let start = Instant::now();
    let result = sender.send_reliably(b"hello", &address);

    assert!(result.is_err());
    assert!(
        start.elapsed() < Duration::from_millis(1500),
        "waiting took {:?}: the timer must not restart when an unwanted packet arrives",
        start.elapsed()
    );
}