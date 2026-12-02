# Path-MTU black holes through tunnels

## What this lesson is trying to teach

A service answers a 64-byte UDP health check through a tunnel. A 1,472-byte request on the same path times out. The extra tunnel header explains how both observations can be true.

### If you remember only these things

- Count the complete encapsulated IP packet against the smallest link MTU in that direction.
- A router sends IPv4 fragmentation feedback toward the outer source. A tunnel ingress may need to signal a smaller inner MTU to the original sender.
- A receiver acknowledgment identifies a size that worked. A single timeout can also mean congestion, random loss or a lost acknowledgment.
- Use a confirmed size for data. Probe larger sizes separately. Recheck a smaller base size when the confirmed size stops working.

### Follow one packet

The path MTU is the largest IP packet that can cross every link without fragmentation. Here, a router-to-router IPv4 tunnel carries an IPv4/UDP packet. Both IP headers have 20 bytes. UDP adds 8. The bottleneck accepts 1,500-byte IP packets. The outer packet has Don’t Fragment (DF) set.

![Lengths at the tunnel boundary and the two feedback paths](tunnel-mtu.png)

| UDP payload | Inner IP | Outer IP | Forwarding outcome |
|---:|---:|---:|---|
| 64 | 92 | 112 | Fits |
| 1,452 | 1,480 | 1,500 | Fits exactly |
| 1,453 | 1,481 | 1,501 | Dropped |
| 1,472 | 1,500 | 1,520 | Dropped |

The router can return ICMP type 3, code 4, with next-hop MTU 1,500. The tunnel ingress subtracts 20 bytes and can signal an inner MTU of 1,480. The originating application can split its message into datagrams with up to 1,452 bytes of UDP payload. A filter on either return leg can leave the sender repeating a packet the router will always drop. This persistent failure at larger sizes is a path-MTU black hole. Ethernet headers fall outside the IP MTU budget. Options, encryption and additional encapsulation can change the budget. [RFC 1191 §2](https://www.rfc-editor.org/rfc/rfc1191.html#section-2) · [RFC 4459 §3.2](https://www.rfc-editor.org/rfc/rfc4459.html#section-3.2)

### Choose a recovery method

| Method | When it fits | Cost or failure mode |
|---|---|---|
| Configure the tunnel MTU | The operator knows the smallest underlay MTU and largest overhead. | A smaller cap uses more packets. A path or encapsulation change can invalidate it. |
| Classical path MTU discovery | Routers and tunnel endpoints can return usable ICMP feedback. | The ingress must associate the quoted packet with the tunnel and account for overhead. Filters can suppress feedback. |
| Datagram packetization-layer discovery | Endpoints can send identifiable padded probes, acknowledge delivery and resize data. | Probe traffic, timers and retries consume time and capacity. Ordinary loss complicates inference. |
| Allow outer IPv4 fragmentation | The tunnel endpoints can sustain reassembly. | Fragments require reassembly state. One missing fragment prevents delivery of the datagram. |

TCP MSS clamping changes TCP segment payloads. It leaves this UDP service's packet sizes unchanged. [RFC 4459 §§3–4](https://www.rfc-editor.org/rfc/rfc4459.html#section-3)

A datagram transport can start with an acknowledged base size, probe upward and keep data at the last confirmed size. A response must identify the particular unfragmented probe. A reverse-path ACK can be small. Repeated loss at the current data size calls for a smaller control probe and a fallback. Retest periodically because paths change. The model uses binary search because the path is fixed and fitting packets always arrive. Production DPLPMTUD also needs paced probes, retries, timers and path-specific state. [RFC 8899 §§4–5](https://www.rfc-editor.org/rfc/rfc8899.html#section-4)

### Run the example

From this directory in the repository:

```sh
cargo run -p topic126-tunnel-pmtu
cargo test -p topic126-tunnel-pmtu
```

The model prints ACK for 64 and 1,452, silence for 1,453 and 1,472, and a largest confirmed payload of 1,452. Tests compare the search with exhaustive enumeration over 351 outer MTUs and check integer boundaries and an invalid range.

On Linux with Python 3, iproute2, raw sockets and unprivileged user namespaces:

```sh
bash linux-path.sh
```

The lab creates a sender, router and peer in disposable network namespaces. The sender constructs an IPv4/UDP packet and hands it to an IPv4 protocol-4 raw socket for outer encapsulation with DF. Linux forwards across virtual interfaces of MTU 1,650 and 1,500. The receiver checks the encapsulated bytes and returns a small UDP acknowledgment carrying the probe token and received length.

In the filtered trial, inspect the router's egress filter counters alongside the application timeouts. The 1,452-byte payload reaches the peer, 1,453 times out, and a fresh probe search ends at 1,452. In a fresh topology with feedback delivered, the 1,472-byte probe produces ICMP reporting MTU 1,500. The sender checks the quoted outer endpoints, protocol and size. The lab exercises outer feedback. Inner ICMP translation by a tunnel appliance is outside its scope.

For a live incident, start on the failing direction and application flow. Compare a known small control with identifiable probes just below and above the suspected boundary. Inspect outer length and DF at the ingress, then trace the quoted ICMP error back through the ingress to the original sender. Capture at a point that shows post-segmentation sizes. A successful small ping only establishes that its own packet fit.
