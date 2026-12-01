# Model results

All three machines ran source commit 7dd918971f6f7d6850a5e4e9ffc49df4b284512f. Each passed three Rust tests. Each matched all 10,220 complete departure schedules from a separate Python oracle.

| Machine | OS and architecture | Rust | Python |
|---|---|---|---|
| Local Mac | Darwin 25.6.0 arm64 | 1.93.1 | 3.13.16 |
| dev-dsk-ahrav-2b-7dc7bd93 | Linux 6.12.115-140.210 AArch64 | 1.93.1 | 3.9.25 |
| xxl | Linux 6.12.115-140.213 x86-64 | 1.93.1 | 3.9.25 |

One process per host ran every H/F sequence of length zero through eight, with H released at ticks zero through nine, under both schedulers. The Rust model selects eligible queue heads each tick. The oracle constructs the trace directly. For a shared FIFO it inserts one gap before the first blocked H. For separate queues it schedules the available F prefix before release and assigns the surviving frames to consecutive slots afterward. Frame identity and departure tick must both match.

| H release tick, HFHF workload | FIFO first F / last frame | Per output first F / last frame |
|---:|---:|---:|
| 0 | 1 / 3 | 1 / 3 |
| 4 | 5 / 7 | 0 / 5 |
| 8 | 9 / 11 | 0 / 9 |

The schedules are deterministic. The three hosts produced identical results. Separate queues serve the free output earlier during a pause, and both policies tie without a pause. Each grant costs one model tick. These values measure logical service times for equal-size frames. Physical latency, link utilization, ECN response and ASIC arbitration were unmeasured. Both Linux hosts lacked /sys/class/infiniband.

With continued H arrivals, the shared FIFO reached five frames at tick 0. S requested an upstream pause. The downstream pause ended at tick 4. At the ends of ticks 4, 5 and 6 the FIFO held four, three and two frames. The upstream sender could transmit again at tick 7. In the separate ring control, six partially occupied states allowed a move. The full ring was stuck and the empty ring had no work.

## Skill audit

Inspected plugin main bbbf73b14e1200d16b6053a67f765459be35cb69. The network-datapath-performance procedure and cases 5, 7 and 25 scope host-side evidence to its queue, direction and observation interval. The multi-GPU hang-triage reference and cases 4 and 9 distinguish transport progress from rank and communicator observations. Neither skill owns Ethernet switch routing or switch buffer configuration. The inspection found no defect in those procedures. Fabric-specific material stays in this lesson. No skill or evaluator change.
