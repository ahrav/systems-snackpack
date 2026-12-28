# Snapshot and overwrite results

Lazy cloning won the 8 MiB rewrite on both hosts. For a 64 KiB edit,
lazy cloning had the lowest median total, but its paired wins against
early unsharing fell below the threshold on both hosts. Those comparisons
tied. A full copy lost every small-edit pair against lazy cloning.

## Elapsed milliseconds

Setup includes the clone or byte copy, any requested unshare, and fsync on
both open files. Write covers the overwrite and the next live file fsync.
Each column reports a separate median. The last column gives the middle
50% of total times, with inclusive quartiles.

| CPU | Edit | Method | Setup | Write | Total | Total range, Q1 to Q3 |
|---|---|---|---:|---:|---:|---:|
| aarch64 | 64 KiB | lazy | 1.851 | 3.660 | 5.539 | 5.189 to 6.699 |
| aarch64 | 64 KiB | early | 3.931 | 2.074 | 7.417 | 5.923 to 7.945 |
| aarch64 | 64 KiB | copy | 16.827 | 3.330 | 20.377 | 10.325 to 31.546 |
| aarch64 | 8 MiB | lazy | 1.742 | 26.053 | 27.749 | 9.430 to 28.538 |
| aarch64 | 8 MiB | early | 7.041 | 30.905 | 38.122 | 10.622 to 60.102 |
| aarch64 | 8 MiB | copy | 19.362 | 28.082 | 51.101 | 13.063 to 59.970 |
| x86_64 | 64 KiB | lazy | 1.149 | 2.365 | 3.530 | 2.860 to 4.123 |
| x86_64 | 64 KiB | early | 2.562 | 1.465 | 4.235 | 3.217 to 5.287 |
| x86_64 | 64 KiB | copy | 28.066 | 2.874 | 30.946 | 30.166 to 33.676 |
| x86_64 | 8 MiB | lazy | 1.047 | 27.953 | 28.951 | 28.410 to 29.269 |
| x86_64 | 8 MiB | early | 28.076 | 31.854 | 60.285 | 59.209 to 61.621 |
| x86_64 | 8 MiB | copy | 28.744 | 32.018 | 60.488 | 59.365 to 61.406 |

For the small edit, lazy beat early in 14 of 18 Arm pairs and 11 of 18
Xeon pairs. Early reduced the median time spent inside the write phase on
both hosts. For full rewrites, lazy beat early in 15 and 17 pairs, and
copy in 16 and 17 pairs. Arm total times varied widely. The rule in the
[README](README.md) describes these runs only.

## Conditions and checks

- Tested commit `a6aae7c38151eb5a99de3858f7174e15869f65f9` on
  December 28, 2026. The topic archive has SHA-256
  `41839771af72c3c0d5abf87dfd3aa7e959910136267ad21eedc7fc3b3b99c115`.
- Linux 6.12.120-145.220.amzn2023 on Arm part 0xd40 and Intel Xeon
  Platinum 8488C. Both used 4 KiB XFS blocks with reflink enabled,
  GCC 11.5.0 with `-std=c11 -O2 -Wall -Wextra -Werror` and Python 3.9.25.
- Each host ran 108 fresh processes. Each used a new dense 8 MiB file,
  synced and read before timing. The writer replaced the first 64 KiB
  or all 8 MiB in sequential 64 KiB calls. Every trial compared all bytes
  and both lengths with independent expected buffers after timing.
  No samples were dropped. Scheduling and other host activity were uncontrolled.
- Both probes reported SSSS, SPSS, SPSS, SSSS, SPSS and verified all
  three files. The tests used unlinked scratch files. They cover neither
  crash recovery nor directory publication. Only the model exhausted space.
- Rust at optimization levels 0 and 3 passed three tests on each host
  and on Apple M5 Pro, Darwin 25.6.0 arm64. Rust versions were 1.98.1
  on Linux Arm and 1.99.0 on Linux x86-64 and macOS. Each build checked
  186,624 six-step traces against full byte copies and generation histories.
  The example and doctest also passed on all three machines.
