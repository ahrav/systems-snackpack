# RoCE pause propagation

Priority Flow Control (PFC) lets an Ethernet receiver suspend selected priorities on one link. The peer can transmit other eligible priorities. Queues sharing the paused link and priority wait together.

![Switch S with one shared FIFO and two outputs. The busy output pauses its link. S can separately pause its sender.](pause.png)

Switch S holds H1 F1 H2 F2. The H destination pauses priority 3 through tick 3. The F destination can receive. Compare one shared first-in, first-out queue with a queue per output. Both schedulers can grant one frame per tick and choose the oldest eligible queue head. Both preserve order per output. All four frames start in S. Labels H and F denote different outputs carrying the same priority.

Run from the workspace root:

```sh
cargo run -p topic125-roce-pause
cargo test -p topic125-roce-pause
python3 topics/125-roce-pause/oracle.py target/debug/topic125-roce-pause
```

The FIFO first serves H1 at tick 4, then F1 at tick 5. The per-output scheduler serves F1 at tick 0. Separate queues cost scheduler and buffer state. They help only if the waiting frame has an eligible output.

The second trace adds one H arrival per permitted tick. S serves its FIFO head, admits an arrival, and checks occupancy. At five frames it pauses its sender. At two it resumes the sender. The change takes effect next tick. The downstream H link resumes at tick 4. S can release its upstream pause only after tick 6. The pending F traffic at the sender would be subject to this same priority pause.

Real switches need headroom between the pause threshold and buffer exhaustion. At 100 Gb/s, one microsecond at line rate adds 12,500 bytes. Actual sizing depends on the reaction interval, frames already in flight, implementation accounting and buffer sharing. Explicit Congestion Notification (ECN) and endpoint rate control such as DCQCN reduce sustained offered load. PFC absorbs transient pressure while that feedback travels.

In the one-slot ring, each occupied queue needs space at its successor. Each frame requires one such transfer and can then exit. All three full means zero legal first moves. A single hole permits a transfer. This result assumes reserve-before-release, persistent pauses, and no external departure from a held slot. A route cycle alone gives no occupancy or progress evidence. Examine per-priority receive/transmit pause durations, buffer levels, actual forwarding paths and departures across the same interval. Acyclic dependencies prevent this circular wait. A watchdog can restore progress by sacrificing frames.

[IEEE 802.1Qbb](https://1.ieee802.org/dcb/802-1qbb/) defines priority scope. [Guo et al.](https://www.microsoft.com/en-us/research/wp-content/uploads/2016/11/rdma_sigcomm2016.pdf) describe production congestion spreading and routing deadlocks. [Microsoft's deployment report](https://www.microsoft.com/en-us/research/wp-content/uploads/2023/03/RDMA_Experience_Paper_TR-1.pdf) covers headroom and congestion feedback. [NVIDIA's QoS documentation](https://docs.nvidia.com/networking-ethernet-software/cumulus-linux-512/Layer-1-and-Switch-Ports/Quality-of-Service/) describes watchdog behavior.
