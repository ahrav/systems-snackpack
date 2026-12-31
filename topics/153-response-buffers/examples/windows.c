// Two nghttp2 peers exchange frames in memory. The client controls both windows.
#include <assert.h>
#include <nghttp2/nghttp2.h>
#include <stdio.h>
#include <string.h>
#ifdef NDEBUG
#error "Build with assertions enabled"
#endif
#define FIELD(k,v) {(uint8_t *)(k), (uint8_t *)(v), sizeof(k)-1, sizeof(v)-1, 0}

static void transfer(nghttp2_session *src, nghttp2_session *dst) {
    const uint8_t *data;
    ssize_t n;
    while ((n = nghttp2_session_mem_send(src, &data)) > 0)
        assert(nghttp2_session_mem_recv(dst, data, (size_t)n) == n);
    assert(n == 0);
}

static ssize_t produce(nghttp2_session *s, int32_t id, uint8_t *buf, size_t n,
                       uint32_t *flags, nghttp2_data_source *src, void *ctx) {
    (void)s; (void)src; (void)ctx;
    if (id == 3) {
        n = 1;
        *flags |= NGHTTP2_DATA_FLAG_EOF;
    }
    memset(buf, id, n);
    return (ssize_t)n;
}

static int received(nghttp2_session *s, uint8_t flags, int32_t id,
                    const uint8_t *buf, size_t n, void *ctx) {
    (void)s; (void)flags;
    assert(id == 1 || id == 3);
    for (size_t i = 0; i < n; i++) assert(buf[i] == id);
    ((size_t *)ctx)[id] += n;
    return 0;
}

static void exercise(int window) {
    nghttp2_session *client, *server;
    nghttp2_option *opt;
    nghttp2_session_callbacks *cb;
    size_t seen[4] = {0};
    assert(!nghttp2_option_new(&opt));
    nghttp2_option_set_no_auto_window_update(opt, 1);
    assert(!nghttp2_session_callbacks_new(&cb));
    assert(!nghttp2_session_server_new(&server, cb, NULL));
    nghttp2_session_callbacks_set_on_data_chunk_recv_callback(cb, received);
    assert(!nghttp2_session_client_new2(&client, cb, seen, opt));
    nghttp2_session_callbacks_del(cb);
    nghttp2_option_del(opt);

    nghttp2_settings_entry setting = {NGHTTP2_SETTINGS_INITIAL_WINDOW_SIZE, (uint32_t)window};
    assert(!nghttp2_submit_settings(client, 0, &setting, 1));
    assert(!nghttp2_submit_settings(server, 0, NULL, 0));
    nghttp2_nv req[] = {FIELD(":method","GET"), FIELD(":scheme","https"),
                        FIELD(":authority","example.test"), FIELD(":path","/")};
    nghttp2_nv res[] = {FIELD(":status","200")};
    for (int id = 1; id <= 3; id += 2)
        assert(nghttp2_submit_request(client, NULL, req, 4, NULL, NULL) == id);
    transfer(client, server);
    nghttp2_data_provider body = {.read_callback = produce};
    assert(!nghttp2_submit_response(server, 1, res, 1, &body));
    transfer(server, client);
    assert(seen[1] == (size_t)window);
    assert(nghttp2_session_get_stream_remote_window_size(server, 1) == 0);
    int left = nghttp2_session_get_remote_window_size(server);
    assert(left == 65535 - window);
    assert(nghttp2_session_get_stream_remote_window_size(server, 3) == window);
    assert(!nghttp2_submit_response(server, 3, res, 1, &body));
    transfer(server, client);
    assert(seen[3] == (left > 0 ? 1u : 0u));
    printf("A=%zu connection_before_B=%d B=%zu", seen[1], left, seen[3]);
    if (!left) {
        assert(!nghttp2_submit_window_update(client, 0, 0, 1));
        transfer(client, server);
        transfer(server, client);
        assert(seen[3] == 1 && seen[1] == 65535);
        printf(" B_after_connection_update=%zu", seen[3]);
    }
    puts("");
    nghttp2_session_del(client);
    nghttp2_session_del(server);
}

int main(void) {
    printf("nghttp2 %s\n", nghttp2_version(0)->version_str);
    exercise(16383);
    exercise(65535);
}
