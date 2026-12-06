## Positive and Negative ACKs

### Task

Add to your data packet some method for detecting at least a single bit error, e.g. CRC8, you can use possible built-in methods in programming languages.
   
### Running the application

The application consists of a UDP server and a client. Start the server first, then launch the client in a separate terminal.

### 1. Start the server

```cargo run --bin server```

### 2. Start the client

Open another terminal in the same project directory and run:

```cargo run --bin client```

### 3. Send messages

Type a message in the client terminal and press Enter. The server displays the received message.

To stop the application, type ```exit``` in the client terminal.
