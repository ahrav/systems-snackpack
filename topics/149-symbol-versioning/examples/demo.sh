#!/usr/bin/env bash
set -eu
mkdir old dual
cat > lib.c <<'C'
int fixed(int n) { return n / 4096 + (n % 4096 != 0); }
#ifdef DUAL
int sized(int n, int k) { return n / k + (n % k != 0); }
__asm__(".symver fixed,blocks@BLK_1");
__asm__(".symver sized,blocks@@BLK_2");
#else
__asm__(".symver fixed,blocks@@BLK_1");
#endif
C
echo 'BLK_1 { local: fixed; sized; };' > old.map
echo 'BLK_1 { local: fixed; sized; }; BLK_2 {} BLK_1;' > dual.map
so=libblocks.so.1
for dir in old dual; do
  gcc -O2 -fPIC -shared -D"${dir^^}" lib.c -Wl,-soname,$so \
    -Wl,--version-script=$dir.map -o "$dir/$so"
done
cat > client.c <<'C'
#include <stdio.h>
#ifdef NEW
extern int blocks(int, int);
int main(void) { printf("%d\n", blocks(4097, 1024)); }
#else
extern int blocks(int);
int main(void) { printf("%d\n", blocks(4097)); }
#endif
C
gcc client.c "old/$so" -o c1
gcc -DNEW client.c "dual/$so" -o c2
readelf -W --dyn-syms "dual/$so" | grep blocks
LD_LIBRARY_PATH=$PWD/old ./c1
LD_LIBRARY_PATH=$PWD/dual ./c1
LD_LIBRARY_PATH=$PWD/dual ./c2
if LD_LIBRARY_PATH=$PWD/old ./c2; then exit 1; fi
