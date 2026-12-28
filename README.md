## Go-Back-N &#9989;

Reliability is often not useful without efficiency and it is not efficient to wait for an ACK for each data packet before we can send the next data packet. Go-Back-N (GBN) is a pipelined reliable transport protocol (a variant is used e.g. by TCP on default). Pipelining means that we can send more than one packet on the route (often defined as size of sender window) before we have to stop and wait for ACKs. For help refer to e.g. Kurose & Ross: Computer Networking: A Top-Down Approach Chapter 3.4.

### Tasks

1. Implement GBN on top of UDP.

[View - Go-Back-N implementation](https://github.com/Smuli99/Tietoliikenneprotokollat-2/tree/go-back-n/tasks/task-1)
