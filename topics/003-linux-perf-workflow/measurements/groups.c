// Linux. Count one child from exec to exit. Each strong group contains two
// user events. Repeat identical groups to vary their access to counters.
#define _GNU_SOURCE
#include <linux/perf_event.h>
#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

static int event(pid_t child, int group, uint64_t config) {
    struct perf_event_attr a = {
        .size = sizeof a, .type = PERF_TYPE_HARDWARE, .config = config,
        .disabled = group < 0, .enable_on_exec = group < 0,
        .exclude_kernel = 1, .exclude_hv = 1, .exclude_guest = 1,
        .read_format = PERF_FORMAT_GROUP | PERF_FORMAT_TOTAL_TIME_ENABLED |
                       PERF_FORMAT_TOTAL_TIME_RUNNING
    };
    int fd = syscall(SYS_perf_event_open, &a, child, -1, group, PERF_FLAG_FD_CLOEXEC);
    if (fd < 0) { perror("perf_event_open"); exit(1); }
    return fd;
}

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    int groups = atoi(argv[1]), fd[8], start[2];
    if ((groups != 1 && groups != 8) || pipe(start)) return 2;
    pid_t pid = fork();
    if (pid == -1) return 1;
    if (pid == 0) {
        char c;
        close(start[1]);
        if (read(start[0], &c, 1) != 1) _exit(1);
        close(start[0]);
        execl("./price", "price", argv[2], "mixed", "512", (char *)NULL);
        _exit(1);
    }
    close(start[0]);
    for (int i = 0; i < groups; ++i) {
        fd[i] = event(pid, -1, PERF_COUNT_HW_BRANCH_INSTRUCTIONS);
        event(pid, fd[i], PERF_COUNT_HW_BRANCH_MISSES);
    }
    if (write(start[1], "x", 1) != 1) return 1;
    close(start[1]);
    int status;
    if (waitpid(pid, &status, 0) != pid || !WIFEXITED(status) || WEXITSTATUS(status)) return 1;
    for (int i = 0; i < groups; ++i) {
        uint64_t v[5]; // member count, enabled ns, running ns, branches, misses
        if (read(fd[i], v, sizeof v) != sizeof v || v[0] != 2 || !v[2] || v[1] < v[2]) {
            fputs("invalid group reading\n", stderr);
            return 1;
        }
        printf("%d,%" PRIu64 ",%" PRIu64 ",%" PRIu64 ",%" PRIu64 "\n",
               i, v[1], v[2], v[3], v[4]);
    }
    return 0;
}
