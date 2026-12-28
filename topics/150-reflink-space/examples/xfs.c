// Linux XFS test. Run in a disposable directory on a reflink-enabled mount.
#define _GNU_SOURCE
#include <err.h>
#include <fcntl.h>
#include <linux/fiemap.h>
#include <linux/fs.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#define CHECK(call) do { if ((call) < 0) err(1, "%s", #call); } while (0)
enum { block = 4096, chunk = 65536, size = 8 * 1024 * 1024 };
static unsigned char original[size], changed[size], actual[size];

static int scratch(void) {
    char name[] = "cow.XXXXXX";
    int fd = mkstemp(name);
    CHECK(fd);
    CHECK(unlink(name));
    return fd;
}

// Treat a short transfer as an invalid trial and stop.
static void put(int fd, const void *src, size_t n, off_t off) {
    ssize_t written = pwrite(fd, src, n, off);
    CHECK(written);
    if ((size_t)written != n) errx(1, "short write");
}

static void verify(int fd, const void *expected, size_t n) {
    struct stat st;
    CHECK(fstat(fd, &st));
    ssize_t bytes = pread(fd, actual, n, 0);
    CHECK(bytes);
    if (st.st_size != (off_t)n || (size_t)bytes != n || memcmp(actual, expected, n))
        errx(1, "length or content mismatch");
}

static void sharing(int fd, const char *phase, const char *expected) {
    struct fiemap *m = calloc(1, sizeof(*m) + 8 * sizeof(struct fiemap_extent));
    if (!m) err(1, "calloc");
    m->fm_length = 4 * block;
    m->fm_flags = FIEMAP_FLAG_SYNC;
    m->fm_extent_count = 8;
    CHECK(ioctl(fd, FS_IOC_FIEMAP, m));
    char marks[] = "????";
    for (unsigned i = 0; i < m->fm_mapped_extents; i++) {
        const struct fiemap_extent *e = &m->fm_extents[i];
        for (unsigned j = 0; j < 4; j++) {
            if (e->fe_logical <= j * block &&
                e->fe_logical + e->fe_length >= (j + 1) * block)
                marks[j] = (e->fe_flags & FIEMAP_EXTENT_SHARED) ? 'S' : 'P';
        }
    }
    free(m);
    printf("%s %s\n", phase, marks);
    if (strcmp(marks, expected)) errx(1, "expected XFS sharing flags %s", expected);
}

static void probe(void) {
    int live = scratch(), s0 = scratch(), s1 = scratch();
    const size_t n = 4 * block;
    put(live, original, n, 0);
    CHECK(fsync(live));
    CHECK(ioctl(s0, FICLONE, live));
    sharing(live, "clone", "SSSS");
    CHECK(fallocate(live, FALLOC_FL_UNSHARE_RANGE, block, block));
    CHECK(fsync(live));
    verify(live, original, n);
    sharing(live, "unshare", "SPSS");
    put(live, changed, block, block);
    CHECK(fsync(live));
    sharing(live, "overwrite", "SPSS");
    CHECK(ioctl(s1, FICLONE, live));
    sharing(live, "reclone", "SSSS");
    put(live, changed + block, block, block);
    CHECK(fsync(live));
    sharing(live, "overwrite-again", "SPSS");
    verify(s0, original, n);
    memcpy(original + block, changed, block);
    verify(s1, original, n);
    memcpy(original + block, changed + block, block);
    verify(live, original, n);
    CHECK(close(s0));
    CHECK(close(s1));
    CHECK(close(live));
    puts("all bytes verified");
}

static int64_t now(void) {
    struct timespec t;
    CHECK(clock_gettime(CLOCK_MONOTONIC, &t));
    return (int64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

int main(int argc, char **argv) {
    for (int i = 0; i < size; i++) {
        original[i] = (unsigned char)(17 + i / block);
        changed[i] = original[i] ^ 0xff;
    }
    if (argc == 1) {
        probe();
        return 0;
    }
    if (argc != 3 || (strcmp(argv[1], "copy") && strcmp(argv[1], "lazy") &&
        strcmp(argv[1], "early")) || (strcmp(argv[2], "small") && strcmp(argv[2], "full")))
        errx(1, "usage: xfs [copy|lazy|early small|full]");
    int live = scratch(), snap = scratch();
    int end = !strcmp(argv[2], "small") ? chunk : size;
    put(live, original, size, 0);
    CHECK(fsync(live));
    verify(live, original, size);
    int64_t start = now();
    if (!strcmp(argv[1], "copy")) {
        for (int off = 0; off < size; off += chunk) {
            ssize_t got = pread(live, actual, chunk, off);
            CHECK(got);
            if (got != chunk) errx(1, "short read");
            put(snap, actual, chunk, off);
        }
    } else {
        CHECK(ioctl(snap, FICLONE, live));
        if (!strcmp(argv[1], "early"))
            CHECK(fallocate(live, FALLOC_FL_UNSHARE_RANGE, 0, end));
    }
    CHECK(fsync(snap));
    CHECK(fsync(live));
    int64_t ready = now();
    for (int off = 0; off < end; off += chunk)
        put(live, changed + off, chunk, off);
    CHECK(fsync(live));
    int64_t done = now();
    verify(snap, original, size);
    memcpy(original, changed, end);
    verify(live, original, size);
    CHECK(close(live));
    CHECK(close(snap));
    printf("%lld,%lld,%lld\n", (long long)(ready-start),
           (long long)(done-ready), (long long)(done-start));
}
