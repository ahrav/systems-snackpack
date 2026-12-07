// Single-use glibc test client with an explicit, loopback-only resolver state.
#include <arpa/inet.h>
#include <netdb.h>
#include <resolv.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

int main(int argc, char **argv) {
    if (argc != 4) return 2;
    struct __res_state s = {0};
    s.options = RES_INIT | RES_DEFNAMES | RES_DNSRCH | RES_RECURSE;
    s.ndots = atoi(argv[2]);
    s.retrans = 1;
    s.retry = 2;
    s.nscount = 1;
    s.nsaddr_list[0] = (struct sockaddr_in){
        .sin_family = AF_INET, .sin_port = htons(atoi(argv[1])),
        .sin_addr.s_addr = htonl(INADDR_LOOPBACK)
    };
    s.dnsrch[0] = "shop.svc.cluster.local";
    s.dnsrch[1] = "svc.cluster.local";
    s.dnsrch[2] = "cluster.local";
    unsigned char packet[512];
    struct timespec start, end;
    if (clock_gettime(CLOCK_MONOTONIC, &start)) return 2;
    int len = res_nsearch(&s, argv[3], ns_c_in, ns_t_a, packet, sizeof packet);
    if (clock_gettime(CLOCK_MONOTONIC, &end)) return 2;
    char result[INET_ADDRSTRLEN] = "missing";
    if (len < 0) {
        if (s.res_h_errno != HOST_NOT_FOUND) return 3;
    } else {
        ns_msg msg;
        ns_rr rr;
        if ((size_t)len > sizeof packet || ns_initparse(packet, len, &msg)
            || ns_parserr(&msg, ns_s_an, 0, &rr) || ns_rr_type(rr) != ns_t_a
            || ns_rr_rdlen(rr) != 4
            || !inet_ntop(AF_INET, ns_rr_rdata(rr), result, sizeof result))
            return 4;
    }
    printf("%s %.3f\n", result, 1000.0 * (end.tv_sec - start.tv_sec)
                                 + (end.tv_nsec - start.tv_nsec) / 1e6);
    return 0;
}
