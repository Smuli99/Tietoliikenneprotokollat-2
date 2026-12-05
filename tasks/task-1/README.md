## Virtual Socket

### Tasks 

1. Make an application for testing purposes, e.g. client sends data to server and server displays it on screen.
It is enough for the application to send data only in one direction (and later acknowledgements in the other).
Use the test application to test what you implement later.

2. Make a virtual socket that randomly drops a received packet (i.e. does not pass it to UDP socket or to the application)

3. Add to the virtual socket: randomly delays a received packet, before passing it forward

4. Add to the virtual socket: randomly generates bit errors on the data of the received packet, a single bit error is enough.
   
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
