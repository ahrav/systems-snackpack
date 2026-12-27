# 149. Shared library symbol versioning and rolling ABI upgrades

Ship a library that serves both call signatures before deploying two-argument
callers. Restore one-argument callers before reverting the library.

`libblocks.so.1` originally counted 4,096-byte blocks. The new call takes the
block size as a second argument. A preserved executable requests the version
it linked against. A fresh link of an ordinary bare reference takes the
current default, even when the old object still passes one argument.

Run the portable check from the workspace root.

```sh
cargo test -p symbol-versioning
cargo run -p symbol-versioning --example rollout
```

Run the native check on Linux with glibc, GNU binutils, GCC and Bash 4+.

```sh
bash topics/149-symbol-versioning/examples/verify.sh
```

To inspect the images yourself, run these commands from the workspace root.
The last launch in the demo deliberately asks the old library for BLK_2.

```sh
demo="$PWD/topics/149-symbol-versioning/examples/demo.sh"
scratch=$(mktemp -d)
cd "$scratch"
bash "$demo"
readelf -WdV c2
readelf -W --dyn-syms dual/libblocks.so.1 | grep blocks
LD_DEBUG=versions,bindings LD_LIBRARY_PATH="$PWD/dual" ./c1 2>&1 | grep BLK
```

The model assumes ordinary strong C functions, a single versioned provider,
nonnegative byte counts and positive block sizes. It checks the caller's
declared signature separately. The loader checks names and versions. Test
the returned value to catch behavior changes.

[Results](results.md) · [GNU ld version scripts](https://sourceware.org/binutils/docs/ld/VERSION.html) ·
[GNU as aliases](https://sourceware.org/binutils/docs/as/Symver.html) ·
[SONAME](https://sourceware.org/binutils/docs/ld/Options.html) ·
[glibc version checks](https://codebrowser.dev/glibc/glibc/elf/dl-version.c.html) ·
[Loader diagnostics](https://man7.org/linux/man-pages/man8/ld.so.8.html)
