# 150. Reflinks and space for the next overwrite

Count the distinct blocks that the live file and retained snapshots still
reference. Before admitting a batch, count the shared positions it must
change. A new clone can share a previously private range again.

Run the model from the workspace root.

```sh
cargo test -p reflink-space
cargo run -p reflink-space --example budget
```

Four dense blocks share a budget of six. After the second snapshot, the
next two positions need two copies and only one fits. Expiring the oldest
snapshot frees exactly one block. The model assumes in-place private
overwrites, free metadata and atomic refusals. A real filesystem can
allocate larger extents and report partial writes or delayed errors.

Run the native probe on Linux from a directory on reflink-enabled XFS
with 4 KiB blocks. The program uses disposable files in its working directory.
The probe checks each file's bytes and samples the live file's sharing flags.
Expect SSSS, SPSS, SPSS, SSSS, SPSS. S means XFS reported shared storage.
P means the flag was clear on this test mount.

```sh
src="$PWD/topics/150-reflink-space/examples"
dir=$(mktemp -d ./cow-test.XXXXXXXX)
(
  set -eu
  cd "$dir"
  cc -std=c11 -O2 -Wall -Wextra -Werror "$src/xfs.c" -o xfs
  ./xfs
  python3 "$src/compare.py"
  rm xfs
)
rmdir "$dir"
```

The timing experiment compares an ordinary byte copy, a lazy clone, and
a clone followed by unsharing exactly the live range about to change.
Use a full copy when files cannot share storage. Use lazy clones for
sparse changes when allocation failures are recoverable. Unshare known
write ranges after cloning when space must be secured in advance.
Check the result before admission. Coordinate new clones with writers.
Use a separate application checkpoint for a group of files. Durable
publication also requires syncing the file and its directory.

Each host runs 18 matched groups per workload, three of every order.
Use the lowest median total time as a descriptive winner only if it is
at least 10% lower than both alternatives and faster in at least 15 of
18 pairs against each. Otherwise report a tie. Keep every trial and
stop on any transfer, content or system call error.

[Results](results.md) · [Clone semantics](https://man7.org/linux/man-pages/man2/ioctl_ficlonerange.2.html) ·
[Range unsharing](https://man7.org/linux/man-pages/man2/fallocate.2.html) ·
[FIEMAP](https://docs.kernel.org/filesystems/fiemap.html) ·
[File and directory sync](https://man7.org/linux/man-pages/man2/fsync.2.html)
