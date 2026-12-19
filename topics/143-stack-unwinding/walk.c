// Controlled Linux GCC fixture. The two-word record applies only to these builds.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <execinfo.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#if !(defined(__linux__) && (defined(__x86_64__) || defined(__aarch64__)))
#error Requires a tested Linux frame layout
#endif
#define KEEP __attribute__((noipa))
enum mode { NONE, FP, CFI };
static void *expected[3], *pc[4];
static uint64_t ns(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) abort();
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

// Only follow links to live frame addresses registered by our own callers.
// Ordinary synchronous calls, fixed depth, unsigned return addresses.
KEEP unsigned capture(enum mode mode) {
    if (mode == FP) {
        void *p = __builtin_frame_address(0);
        for (int i = 0; i < 4; ++i) {
            void *pair[2];
            memcpy(pair, p, sizeof pair);
            pc[i] = pair[1];
            if (i < 3 && pair[0] != expected[i]) abort();
            p = pair[0];
        }
    } else if (mode == CFI) {
        void *frames[5];
        if (backtrace(frames, 5) != 5) abort();
        memcpy(pc, frames + 1, sizeof pc);
    }
    return 1;
}
static inline __attribute__((always_inline)) unsigned mix(unsigned x, enum mode m) {
    return x * 33u + capture(m);
}
KEEP unsigned scan(enum mode m, unsigned n, uint64_t *elapsed) {
    expected[0] = __builtin_frame_address(0);
    unsigned x = 0;
    for (int i = 0; i < 256; ++i) x = mix(x, m);
    uint64_t start = ns();
    x = 0;
    for (unsigned i = 0; i < n; ++i) x = mix(x, m);
    *elapsed = ns() - start;
    return x;
}
KEEP unsigned route(enum mode m, unsigned n, uint64_t *t) {
    expected[1] = __builtin_frame_address(0);
    return scan(m, n, t);
}
KEEP unsigned serve(enum mode m, unsigned n, uint64_t *t) {
    expected[2] = __builtin_frame_address(0);
    return route(m, n, t);
}
int main(int argc, char **argv) {
    if (argc != 3) return 2;
    enum mode m = !strcmp(argv[1], "fp") ? FP : !strcmp(argv[1], "cfi") ? CFI : NONE;
    unsigned n = strtoul(argv[2], NULL, 10);
    if (!n || (m == NONE && strcmp(argv[1], "none"))) return 2;
    uint64_t elapsed;
    unsigned result = serve(m, n, &elapsed);
    printf("%u %" PRIu64, result, elapsed);
    if (m != NONE) for (int i = 0; i < 4; ++i) {
        Dl_info info;
        if (!dladdr(pc[i], &info) || !info.dli_sname) abort();
        printf(" %s", info.dli_sname);
    }
    puts("");
}
