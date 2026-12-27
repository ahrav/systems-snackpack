#!/usr/bin/env bash
# Linux, glibc and GNU binutils. Build only the sources next to this script.
set -euo pipefail
export LC_ALL=C
unset LD_PRELOAD LD_AUDIT LD_LIBRARY_PATH LD_DEBUG LD_BIND_NOW
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
cd "$tmp"
so=libblocks.so.1
gcc --version | head -1
command -v gcc ld readelf
gcc -print-prog-name=ld
gcc -Wl,--version 2>&1 | grep 'GNU ld'
readelf --version | head -1
getconf GNU_LIBC_VERSION
bash -x "$here/demo.sh" >demo.out 2>demo.err
cat demo.out demo.err
test "$(tail -3 demo.out)" = $'2\n2\n5'
grep -q "version .*BLK_2.* not found" demo.err
mkdir partial drift
# Keep both nodes while withholding the new export.
sed 's/blocks@@BLK_2/spare@@BLK_2/' lib.c > partial.c
# Keep the original prototype and tag while changing the units.
sed 's/4096/1024/g' lib.c > drift.c
for kind in partial drift; do
    gcc -O2 -fPIC -shared -DDUAL "$kind.c" -Wl,-soname,$so \
        -Wl,--version-script=dual.map -o "$kind/$so"
done
gcc -c client.c -o old.o
gcc old.o dual/$so -o relinked
# Inspect only. The object supplies one argument and the new default expects two.
readelf -Wr old.o | grep blocks
for exe in c1 c2 relinked; do
    readelf -Wd "$exe" | grep "NEEDED.*\[$so\]"
    version=BLK_2
    if [[ "$exe" = c1 ]]; then version=BLK_1; fi
    readelf -Wr "$exe" | grep "blocks@$version"
    readelf -WV "$exe" | grep "Name: $version"
done
readelf -Wl c1 | grep 'Requesting program interpreter'
readelf -Wd c2
readelf -W --dyn-syms dual/$so | grep -q 'blocks@BLK_1$'
readelf -W --dyn-syms dual/$so | grep -q 'blocks@@BLK_2$'
for lib in */$so; do
    readelf -Wd "$lib" | grep "SONAME.*\[$so\]"
    readelf -W --dyn-syms "$lib" | grep -E 'blocks@|spare@'
    readelf -WV "$lib" | grep 'Name: BLK_'
done
sha256sum c1 c2 relinked */$so
# A version check, a symbol lookup and the executed result are distinct.
for mode in default now; do
    if [[ "$mode" = now ]]; then export LD_BIND_NOW=1; fi
    for pair in 'c1 old 2 1' 'c1 dual 2 1' 'c2 dual 5 2' 'c1 drift 5 1'; do
        read -r exe dir count v <<< "$pair"
        LD_DEBUG=versions,bindings LD_LIBRARY_PATH="$tmp/$dir" "./$exe" >out 2>trace
        test "$(cat out)" = "$count"
        grep "binding file .* to .*/$dir/$so .*blocks.*BLK_$v" trace
        echo "$mode $exe $dir got=$count"
    done
    for dir in old partial; do
        if LD_LIBRARY_PATH="$tmp/$dir" ./c2 >out 2>err; then exit 1; fi
        test ! -s out
        if [[ "$dir" = old ]]; then
            grep 'version .*BLK_2.* not found' err
        else
            grep 'undefined symbol: blocks, version BLK_2' err
        fi
    done
done
# Widen before adding the ceiling adjustment, independently of lib.c.
cat > oracle.c <<'C'
#include <limits.h>
#include <stdio.h>
#ifdef NEW
extern int blocks(int, int);
#else
extern int blocks(int);
#endif
int main(void) {
    const int sizes[] = {1, 3, 1024, 4096, INT_MAX};
    unsigned checked = 0;
    for (unsigned i = 0; i < sizeof sizes / sizeof *sizes; ++i) {
        int k = sizes[i];
#ifndef NEW
        if (k != 4096) continue;
#endif
        for (int j = 0; j <= 8194; ++j) {
            int n = j == 8194 ? INT_MAX : j;
            long long want = ((long long)n + k - 1) / k;
#ifdef NEW
            int got = blocks(n, k);
#else
            int got = blocks(n);
#endif
            if (got != want) {
                fprintf(stderr, "n=%d k=%d got=%d want=%lld\n", n,k,got,want);
                return 1;
            }
            ++checked;
        }
    }
    printf("%u calls passed\n", checked);
}
C
gcc -O2 -Wall -Wextra -Werror oracle.c old/$so -o fixed
gcc -O2 -Wall -Wextra -Werror -DNEW oracle.c dual/$so -o sized
LD_LIBRARY_PATH=$tmp/old ./fixed
LD_LIBRARY_PATH=$tmp/dual ./fixed
LD_LIBRARY_PATH=$tmp/dual ./sized
if LD_LIBRARY_PATH=$tmp/drift ./fixed 2>err; then exit 1; fi
grep -x 'n=1025 k=4096 got=2 want=1' err
echo 'Native checks passed'
