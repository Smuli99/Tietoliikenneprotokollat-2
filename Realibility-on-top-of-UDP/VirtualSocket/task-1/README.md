## Tasks

1. Make an application for testing purposes, e.g. client sends data to server and server displays it on screen.
It is enough for the application to send data only in one direction (and later acknowledgements in the other).
Use the test application to test what you implement later.

2. Make a virtual socket that randomly drops a received packet (i.e. does not pass it to UDP socket or to the application)

3. Add to the virtual socket: randomly delays a received packet, before passing it forward

4. Add to the virtual socket: randomly generates bit errors on the data of the received packet, a single bit error is enough.
