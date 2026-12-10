use std::env::args;
use std::io::{stdin, stdout, Result, Write};

use server::reliability::protocol::Mode;
use server::reliability::Reliability;
use server::virtual_socket::VirtualSocketConfig;

const MAX_MESSAGE_LEN: usize = 1000;

fn main() -> Result<()> {
    let mode = args()
        .nth(1)
        .and_then(|arg| Mode::from_arg(&arg))
        .unwrap_or(Mode::AckNack);

    let mut sender = Reliability::new(
        "127.0.0.1:0",
        VirtualSocketConfig::corrupt_percent_only(30),
        mode,
    )?;

    let server_address = "127.0.0.1:8080";

    println!("UDP client started.");
    println!("Type a message and press Enter to send it.");
    println!("Type 'exit' to stop the client and server.");
    println!("------------------------------------------");

    loop {
        let mut message = String::new();

        print!("Enter message: ");
        stdout().flush()?;
        stdin().read_line(&mut message)?;

        let message = message.trim();

        if message.len() > MAX_MESSAGE_LEN {
            println!("Message too long (max {MAX_MESSAGE_LEN} bytes).");
            continue;
        }

        match sender.send_reliably(message.as_bytes(), server_address) {
            Ok(()) => println!("Message delivered: {message}"),
            Err(e) if message == "exit" => {
                // palvelin voi sulkeutua ennen kuin viimeinen ACK pääsi perille
                println!("No confirmation for 'exit' ({e}), server has probably stopped.");
            }
            Err(e) => println!("Sending message failed: {e}"),
        }

        println!();

        if message == "exit" {
            println!("Stopping client...");
            break;
        }
    }

    println!("Client stopped.");
    Ok(())
}
