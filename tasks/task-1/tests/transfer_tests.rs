use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use server::reliability::protocol::Mode;
use server::reliability::Reliability;
use server::virtual_socket::VirtualSocketConfig;

// lisätään uudet tilat kun valmiina
fn modes() -> Vec<Mode> {
    vec![Mode::AckNack, Mode::AckOnly, Mode::NackOnly]
}

fn run(mode: Mode, messages: &[&str]) -> Vec<String> {
    let config = VirtualSocketConfig::corrupt_percent_only(20);

    let mut receiver = Reliability::new("127.0.0.1:0", config, mode).unwrap();
    let address = receiver.local_addr().unwrap().to_string();
    let (tx, rx) = mpsc::channel();

    thread::spawn(move || loop {
        if let Some(data) = receiver.receive_reliably().unwrap() {
            if tx.send(String::from_utf8(data).unwrap()).is_err() {
                break;
            }
        }
    });

    let mut sender = Reliability::new("127.0.0.1:0", config, mode).unwrap();
    for message in messages {
        sender
            .send_reliably(message.as_bytes(), &address)
            .unwrap_or_else(|err| panic!("{mode:?}: sending '{message}' failed: {err}"));
    }

    let received: Vec<String> = (0..messages.len())
        .map(|_| {
            rx.recv_timeout(Duration::from_secs(2))
                .unwrap_or_else(|_| panic!("{mode:?}: a message never arrived"))
        })
        .collect();

    assert!(rx.try_recv().is_err(), "{mode:?}: a dublicate was delivered");
    received
}

#[test]
fn all_messages_arrive_once_and_in_order() {
    let messages = ["one", "two", "three", "four", "five", "six", "seven", "eight"];

    for mode in modes() {
        assert_eq!(run(mode, &messages), messages, "{mode:?}");
    }
}