use std::env::args;
use std::io::{stdin, stdout, Result, Write};
use std::process::exit;
use std::time::{Duration, Instant};
use server::gbn::GbnTransport;
use server::virtual_socket::VirtualSocketConfig;

const MAX_MESSAGE_LEN: usize = 1000;
const DEFAULT_WINDOW: usize = 5;

fn deliver(
    sender: &mut GbnTransport,
    messages: impl Iterator<Item = String>,
    to: &str,
) -> Result<Duration> {
    let start = Instant::now();

    for message in messages {
        sender.send(message.as_bytes(), to)?;
    }

    sender.flush(to)?;
    Ok(start.elapsed())
}

fn main() -> Result<()> {
    let window = match args().nth(1) {
        None => DEFAULT_WINDOW,
        Some(arg) => match arg.parse::<usize>() {
            Ok(window) if (1..=255).contains(&window) => window,
            _ => {
                eprintln!("Window size must be a number between 1 and 255, got '{arg}'.");
                exit(1);
            }
        }
    };

    let config = VirtualSocketConfig {
        drop_percent: 10,
        corrupt_percent: 10,
        delay_percent: 50,
        min_delay_ms: 0,
        max_delay_ms: 20,
    };

    let timeout = Duration::from_millis(500);

    let mut sender = GbnTransport::new("127.0.0.1:0", config, window, timeout)?;
    let server_address = "127.0.0.1:8080";

    println!("Client started. Window size: {window}");
    println!("Type a message and press Enter to send it.");
    println!("Type 'burst N' to send N numbered messages at once.");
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

        let is_exit = message == "exit";
        if is_exit {
            sender.set_max_retries(3);
        }

        let outcome = if message == "burst" || message.starts_with("burst ") {
            let Ok(count) = message["burst".len()..].trim().parse::<usize>() else {
                println!("Usage: burst <count>");
                continue;
            };

            deliver(
                &mut sender,
                (0..count).map(|i| format!("message {i}")),
                server_address,
            ).map(|elapsed| {
                format!("Burst of {count} messages delivered in {} ms", elapsed.as_millis())
            })
        } else {
            deliver(&mut sender, std::iter::once(message.to_string()), server_address).map(
                |elapsed| format!("Message delivered: {message} ({} ms)", elapsed.as_millis()),
            )
        };

        match outcome {
            Ok(text) => println!("{text}"),
            Err(error) if is_exit => {
                println!("No confirmation for 'exit' ({error}), server has probably stopped.");
            }
            Err(error) => {
                println!("Sending failed: {error}. The connection is considered broken.");
                break;
            }
        }

        println!();

        if is_exit {
            println!("Stopping client...");
            break;
        }
    }

    println!("Client stopped.");
    Ok(())
}
