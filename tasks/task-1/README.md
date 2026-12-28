### Running the application

The application consists of a UDP server and a client that communicate using the pipelined Go-Back-N protocol, built on top of UDP.

Start the server first, then launch the client in a separate terminal.

### 1. Start the server

```cargo run --bin server```

### 2. Start the client

Open another terminal in the same project directory and run:

```cargo run --bin client -- <window>```

`<window>` is the window size (1-255, default 5), the maximum number of unacknowledged packets in flight. For example `cargo run --bin client -- 10`.

### 3. Send messages

Type a message in the client terminal and press Enter. The server displays the received message.

Type `burst N` to send N numbered messages at once, for example `burst 50`. The client prints how long the transfer took.

To stop the application, type ```exit``` in the client terminal.

### Protocol trace (optional)

Set the enviroment varible `RDT_TRACE` to see which packets are sent and received

```
RDT_TRACE=1 cargo run --bin server
RDT_TRACE=1 cargo run --bin client
```
