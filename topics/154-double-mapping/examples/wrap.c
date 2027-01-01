#define _DEFAULT_SOURCE
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void) {
    long page = sysconf(_SC_PAGESIZE);
    if (page < 8) return 1;
    size_t c = (size_t)page;
    FILE *f = tmpfile();
    if (!f || ftruncate(fileno(f), page)) return 1;
    char *p = mmap(NULL, 2*c, PROT_NONE, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p == MAP_FAILED) return 1;
    for (int i = 0; i < 2; ++i) {
        char *at = p + i*c;
        if (mmap(at, c, PROT_READ | PROT_WRITE,
                 MAP_SHARED | MAP_FIXED, fileno(f), 0) != at) return 1;
    }
    int fd[2];
    if (pipe(fd) || write(fd[1], "ABCDEFGH", 8) != 8) return 1;
    close(fd[1]);
    ssize_t n = read(fd[0], p + c - 3, 8);
    if (n < 0) return 1;
    printf("received=%zd next=%zu\n", n, (c - 3 + (size_t)n) % c);
    if (n == 8) printf("end=%.3s start=%.5s\n", p + c - 3, p);
    close(fd[0]);
    fclose(f);
    return munmap(p, 2*c) || n != 8;
}
