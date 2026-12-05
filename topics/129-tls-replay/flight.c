// TLS 1.3 in memory. Both server SSL objects use the same internal cache.
#include <openssl/err.h>
#include <openssl/ssl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(x) do { if (!(x)) { \
    fprintf(stderr, "failed at line %d: %s\n", __LINE__, #x); \
    ERR_print_errors_fp(stderr); exit(1); \
} } while (0)

static SSL *peer(SSL_CTX *ctx, int server) {
    SSL *s = SSL_new(ctx);
    BIO *in = BIO_new(BIO_s_mem()), *out = BIO_new(BIO_s_mem());
    CHECK(s && in && out);
    SSL_set_bio(s, in, out);
    if (server) {
        SSL_set_accept_state(s);
    } else {
        CHECK(SSL_set1_host(s, "localhost"));
        SSL_set_connect_state(s);
    }
    return s;
}

static void deliver(SSL *from, SSL *to, SSL *copy) {
    BIO *out = SSL_get_wbio(from);
    while (BIO_ctrl_pending(out)) {
        char buf[4096];
        int n = BIO_read(out, buf, sizeof buf);
        CHECK(n > 0);
        CHECK(BIO_write(SSL_get_rbio(to), buf, n) == n);
        if (copy) CHECK(BIO_write(SSL_get_rbio(copy), buf, n) == n);
    }
}

static void step(SSL *s, SSL *other) {
    int rc = SSL_do_handshake(s);
    CHECK(rc == 1 || SSL_get_error(s, rc) == SSL_ERROR_WANT_READ);
    deliver(s, other, NULL);
}

static void finish(SSL *client, SSL *server) {
    for (int i = 0; i < 8; i++) {
        step(client, server);
        step(server, client);
        if (SSL_is_init_finished(client) && SSL_is_init_finished(server)) return;
    }
    CHECK(0);
}

int main(int argc, char **argv) {
    CHECK(argc == 3);
    SSL_CTX *cc = SSL_CTX_new(TLS_client_method());
    SSL_CTX *sc = SSL_CTX_new(TLS_server_method());
    CHECK(cc && sc);
    CHECK(SSL_CTX_set_min_proto_version(cc, TLS1_3_VERSION));
    CHECK(SSL_CTX_set_max_proto_version(cc, TLS1_3_VERSION));
    CHECK(SSL_CTX_use_certificate_file(sc, argv[1], SSL_FILETYPE_PEM));
    CHECK(SSL_CTX_use_PrivateKey_file(sc, argv[2], SSL_FILETYPE_PEM));
    CHECK(SSL_CTX_load_verify_locations(cc, argv[1], NULL));
    SSL_CTX_set_verify(cc, SSL_VERIFY_PEER, NULL);
    CHECK(SSL_CTX_set_max_early_data(sc, 1024));
    CHECK(!(SSL_CTX_get_options(sc) & SSL_OP_NO_ANTI_REPLAY));

    // Read a marker so the client also processes the preceding session tickets.
    SSL *c0 = peer(cc, 0), *s0 = peer(sc, 1);
    finish(c0, s0);
    CHECK(SSL_write(s0, "!", 1) == 1);
    deliver(s0, c0, NULL);
    char data[64];
    CHECK(SSL_read(c0, data, sizeof data) == 1 && data[0] == '!');
    SSL_SESSION *ticket = SSL_get1_session(c0);
    CHECK(ticket && SSL_SESSION_get_max_early_data(ticket) == 1024);

    SSL *client = peer(cc, 0), *a = peer(sc, 1), *b = peer(sc, 1);
    const char request[] = "reserve K";
    const size_t len = sizeof request - 1;
    size_t n;
    CHECK(SSL_set_session(client, ticket));
    CHECK(SSL_write_early_data(client, request, len, &n) && n == len);
    deliver(client, b, a);
    CHECK(SSL_read_early_data(a, data, sizeof data, &n) == SSL_READ_EARLY_DATA_SUCCESS);
    CHECK(n == len && memcmp(data, request, len) == 0);
    CHECK(SSL_session_reused(a) && !SSL_is_init_finished(a));
    puts("A: reserve K before handshake completion");

    // Only B replies to the client. A never receives a client Finished.
    CHECK(SSL_read_early_data(b, data, sizeof data, &n) == SSL_READ_EARLY_DATA_FINISH);
    CHECK(n == 0);
    deliver(b, client, NULL);
    finish(client, b);
    CHECK(SSL_get_early_data_status(client) == SSL_EARLY_DATA_REJECTED);
    CHECK(SSL_get_early_data_status(b) == SSL_EARLY_DATA_REJECTED);
    puts("B: early data rejected");
    CHECK(SSL_write_ex(client, request, len, &n) && n == len);
    deliver(client, b, NULL);
    CHECK(SSL_read_ex(b, data, sizeof data, &n));
    CHECK(n == len && memcmp(data, request, len) == 0);
    puts("B: reserve K after handshake completion");

    SSL_SESSION_free(ticket);
    SSL_free(client);
    SSL_free(a);
    SSL_free(b);
    SSL_free(c0);
    SSL_free(s0);
    SSL_CTX_free(sc);
    SSL_CTX_free(cc);
    return 0;
}
