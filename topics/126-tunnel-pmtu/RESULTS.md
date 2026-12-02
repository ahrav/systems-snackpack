# Results for 2026-12-02

The Linux forwarding test confirmed the predicted maximum UDP payload of 1,452 bytes on both hosts. A 1,453-byte payload timed out with ICMP filtered. A 64-byte control succeeded after two oversized retries.

| Condition | Linux arm64 | Linux x86-64 |
|---|---|---|
| Filter fragmentation-needed on router egress | 1,452 ACK, 1,453 and 1,472 silent | Same |
| Search with receiver confirmation, base 1,200 and cap 1,472 | 1,452 | 1,452 |
| Router filter counter after probes | 5 dropped ICMP packets | 5 dropped ICMP packets |
| Fresh topology allowing feedback, 1,472-byte payload | Type 3 code 4, next-hop MTU 1,500 | Same |

The oracle was Linux IPv4 forwarding across two veth links with MTUs 1,650 and 1,500. The receiver checked the actual inner packet and returned a token and outer length. The sender checked the quoted packet on an ICMP error. The socket timeout was 350 ms. A timeout alone cannot identify the cause of loss on a real path. Each filter configuration used a fresh namespace and route cache. Each host ran one pair of configurations. These are packet delivery observations. Physical hardware, throughput, application retries under congestion and tunnel-appliance inner ICMP translation were outside the experiment.

Both unit tests passed on macOS arm64 (Darwin 25.6.0), Linux aarch64 (6.12.115-140.210.amzn2023) and Linux x86-64 (6.12.115-140.213.amzn2023). All used rustc 1.93.1, edition 2024, default debug flags. Python was 3.13.16 on macOS and 3.9.25 on both Linux hosts. macOS ran the portable model. The source run used commit `7152095f1d39e5f7c4dde672c0767333f6afb863`. The packet code and commands are in this directory.
