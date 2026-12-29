# Results on 2026-12-29

The missing delete left a stale hit. Both Linux probes rejected the empty
listing after a create and published the correct second listing.

| System | Rust | Python | Histories per build | Kernel probe |
|---|---|---|---:|---|
| Darwin 25.6.0 arm64 | 1.99.0 | 3.13.16 | 823,543 | Linux only |
| Linux 6.12.120-145.220.amzn2023.aarch64 | 1.98.1 | 3.9.25 | 823,543 | Passed |
| Linux 6.12.120-145.220.amzn2023.x86_64 | 1.99.0 | 3.9.25 | 823,543 | Passed |

Run `sh examples/verify.sh`. The code comes from commit
`898ae1e9aba58b2e869dcf01b1e20a984ad189ef`. Each host passed three unit tests
and all seven-action histories at both `rustc --edition=2024 -C opt-level=0`
and `-C opt-level=3`. Each build checked 5,764,801 prefixes and 823,543
quiet rebuilds. The history oracle evaluates the latest start or invalidation
and the first completion after a start. Disk membership comes from the
mutations alone. A separate unit test delivers superseded workers out of order.

Both Linux systems printed the same observations.

```text
limit=16384 build_events=16384 overflow_wd=[-1] live_deletes=0 stale=live/blue
scan=1 discard=empty changed=live/green
scan=2 published=live/green verified=true
```

The controlled writer paused after creating green. The probe checked the
published listing against a fresh glob and the known final set. It used two
stable directories and file names only. The Rust model treats mutation and
its observed invalidation as one action. These checks cover recovery after
observation. They leave notification delay, recursive tree churn, content
changes and sustained-write progress unmeasured. This is a correctness
experiment. The two optimization levels check behavior, not speed.
