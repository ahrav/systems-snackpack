#include <execinfo.h>
#include <stdint.h>
#include <stdio.h>
#define KEEP __attribute__((noinline, noclone))

KEEP int capture(void) {
    void *pc[16];
    int n = backtrace(pc, 16);
    backtrace_symbols_fd(pc, n, 1);
    void *ret = __builtin_extract_return_addr(__builtin_return_address(0));
    printf("0x%lx\n", (unsigned long)(uintptr_t)ret - 1);
    return 1;
}
static inline __attribute__((always_inline)) int mix(void) {
    return capture() + 1;
}
KEEP int scan(void)  { return mix(); }
KEEP int route(void) { return scan(); }
KEEP int serve(void) { return route() + 1; }
int main(void)       { return serve() != 3; }
