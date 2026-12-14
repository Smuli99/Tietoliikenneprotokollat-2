### Running the application

The application consists of a UDP server and a client. Start the server first, then launch the client in a separate terminal.

Available modes:

| Mode        | Protocol                   |
|-------------|----------------------------|
| `ack-nack`  | Positive and negative ACKs |
| `ack-only`  | Positive ACKs only         |
| `nack-only` | Negative ACKs only         |

The default mode is `ack-nack`.

### 1. Start the server

```cargo run --bin server -- <mode>```

For example: `cargo run --bin server -- nack-only`

### 2. Start the client

Open another terminal in the same project directory and run:

```cargo run --bin client -- <mode>```

For example: `cargo run --bin server -- nack-only`

### 3. Send messages

Type a message in the client terminal and press Enter. The server displays the received message.

To stop the application, type ```exit``` in the client terminal.

### Protocol trace (optional)

Set the enviroment varible `RDT_TRACE` to see which packets are sent and received

```
RDT_TRACE=1 cargo run --bin server -- nack-only
RDT_TRACE=1 cargo run --bin client -- nack-only
```
