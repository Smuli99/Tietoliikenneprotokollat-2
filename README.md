## Virtual Socket

### Tasks 

1. Make an application for testing purposes, e.g. client sends data to server and server displays it on screen.
It is enough for the application to send data only in one direction (and later acknowledgements in the other).
Use the test application to test what you implement later. &#9989;

2. Make a virtual socket that randomly drops a received packet (i.e. does not pass it to UDP socket or to the application) &#9989;

3. Add to the virtual socket: randomly delays a received packet, before passing it forward &#9989;

4. Add to the virtual socket: randomly generates bit errors on the data of the received packet, a single bit error is enough. &#9989;

[View - Virtual Socket implementation](https://github.com/Smuli99/Tietoliikenneprotokollat-2/tree/virtualSocket/tasks/task-1)
