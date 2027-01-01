// Read cached file records into a byte ring. Every timed record is consumed immediately.
#define _DEFAULT_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/uio.h>
#include <time.h>
#include <unistd.h>

enum { C = 65536, N = 1024, COUNT = 8192 };
enum method { DIRECT, VECTOR, COPY };
#define CHECK(expr) do { if (!(expr)) { \
    fprintf(stderr, "line %d failed: %s\n", __LINE__, #expr); exit(1); \
} } while (0)

static unsigned char *storage(int shared_twice) {
    long page = sysconf(_SC_PAGESIZE);
    CHECK(page > 0 && C % page == 0);
    FILE *f = tmpfile();
    CHECK(f && ftruncate(fileno(f), C) == 0);
    size_t size = shared_twice ? 2*C : C;
    unsigned char *base = mmap(NULL, size, PROT_NONE, MAP_PRIVATE | MAP_ANON, -1, 0);
    CHECK(base != MAP_FAILED);
    // Replace only our own reservation. Setup failure exits the test process.
    for (size_t off = 0; off < size; off += C) {
        CHECK(mmap(base+off, C, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_FIXED,
                   fileno(f), 0) == base+off);
    }
    CHECK(fclose(f) == 0);
    return base;
}

// Caller supplies an empty ring, start < C and want <= N <= C.
static ssize_t receive(int fd, unsigned char *p, size_t start,
                       size_t want, enum method method) {
    size_t tail = C - start;
    if (method == DIRECT || want <= tail)
        return read(fd, p+start, want);
    if (method == VECTOR) {
        struct iovec parts[2] = {{p+start, tail}, {p, want-tail}};
        return readv(fd, parts, 2);
    }
    unsigned char buf[N];
    ssize_t got = read(fd, buf, want);
    if (got > 0) {
        size_t first = (size_t)got < tail ? (size_t)got : tail;
        memcpy(p+start, buf, first);
        memcpy(p, buf+first, (size_t)got-first);
    }
    return got;
}

static unsigned char byte_at(size_t i) {
    return (unsigned char)((31*i + i/251 + i/65537) % 251);
}

static void verify(void) {
    unsigned char expected[C], src[N];
    for (size_t i = 0; i < N; ++i) src[i] = byte_at(i);
    size_t cases = 0;
    for (int m = DIRECT; m <= COPY; ++m) {
        unsigned char *p = storage(m == DIRECT);
        memset(p, 255, C);
        memset(expected, 255, C);
        if (m == DIRECT) {
            volatile unsigned char *v = p;
            for (size_t i = 0; i < C; ++i) {
                CHECK(v[C+i] == 255);
                v[C+i] = byte_at(i);
                CHECK(v[i] == byte_at(i));
                v[i] = 255;
                CHECK(v[C+i] == 255);
            }
        }
        FILE *f = tmpfile();
        CHECK(f && write(fileno(f), src, N) == N);
        const size_t starts[] = {0, C-N, C-N+1, C-3, C-1};
        const size_t lengths[] = {0, 1, 2, 3, 4, 7, 8, N-1, N};
        for (size_t a = 0; a < sizeof starts/sizeof *starts; ++a) {
            size_t s = starts[a];
            for (size_t b = 0; b < sizeof lengths/sizeof *lengths; ++b) {
                size_t n = lengths[b];
                CHECK(lseek(fileno(f), N-n, SEEK_SET) == (off_t)(N-n));
                CHECK(receive(fileno(f), p, s, N, m) == (ssize_t)n);
                for (size_t j = 0; j < n; ++j) expected[(s+j)%C] = src[N-n+j];
                CHECK(memcmp(p, expected, C) == 0);
                ++cases;
            }
        }
        CHECK(fclose(f) == 0);
        CHECK(munmap(p, m == DIRECT ? 2*C : C) == 0);
    }
    printf("alias_pairs=%d input_cases=%zu\n", C, cases);
}

static uint64_t now(void) {
    struct timespec ts;
    CHECK(clock_gettime(CLOCK_MONOTONIC, &ts) == 0);
    return (uint64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
}

int main(int argc, char **argv) {
    if (argc == 1) { verify(); return 0; }
    CHECK(argc == 3);
    int stream = !strcmp(argv[1], "stream");
    int forced = !strcmp(argv[1], "wrap");
    CHECK(stream || forced || !strcmp(argv[1], "aligned"));
    enum method m = !strcmp(argv[2], "direct") ? DIRECT :
                    !strcmp(argv[2], "vector") ? VECTOR : COPY;
    CHECK(m != COPY || !strcmp(argv[2], "copy"));
    unsigned char *p = storage(m == DIRECT);
    FILE *f = tmpfile();
    CHECK(f);
    int fd = fileno(f);
    unsigned char src[C];
    for (size_t i = 0; i < COUNT*N; i += C) {
        for (size_t j = 0; j < C; ++j) src[j] = byte_at(i+j);
        CHECK(write(fd, src, C) == C);
    }
    const size_t start = forced || stream ? C-3 : 0;
    uint64_t elapsed = 0;
    for (int pass = 0; pass < 2; ++pass) {
        CHECK(lseek(fd, 0, SEEK_SET) == 0);
        size_t s = start;
        uint64_t t = now();
        for (size_t i = 0; i < COUNT; ++i) {
            CHECK(receive(fd, p, s, N, m) == N);
            if (!forced) s = (s+N)%C;
        }
        elapsed = now()-t;
        size_t last = forced ? N : C;
        for (size_t j = 0; j < last; ++j)
            CHECK(p[(start+j)%C] == byte_at(COUNT*N-last+j));
    }
    CHECK(fclose(f) == 0);
    CHECK(munmap(p, m == DIRECT ? 2*C : C) == 0);
    printf("%.3f\n", (double)elapsed/COUNT);
}
