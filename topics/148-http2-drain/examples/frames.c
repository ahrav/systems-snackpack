// Exercise two real nghttp2 sessions in memory. No network or wall clock.
#include <assert.h>
#include <nghttp2/nghttp2.h>
#include <stdint.h>
#include <stdio.h>

#ifdef NDEBUG
#error "The probe needs assertions"
#endif

#define FIELD(k, v) {(uint8_t *)(k), (uint8_t *)(v), sizeof(k)-1, sizeof(v)-1, 0}

struct trace {
    int notices, closed[8], replies[8];
};

static int receive(nghttp2_session *session, const nghttp2_frame *frame, void *data) {
    (void)session;
    struct trace *t = data;
    if (frame->hd.type == NGHTTP2_GOAWAY) {
        assert(frame->hd.stream_id == 0 && frame->goaway.error_code == 0);
        assert(frame->goaway.last_stream_id == (t->notices ? 5 : INT32_MAX));
        ++t->notices;
    }
    if (frame->hd.type == NGHTTP2_HEADERS) {
        assert(frame->hd.stream_id > 0 && frame->hd.stream_id < 8);
        assert(frame->hd.flags & NGHTTP2_FLAG_END_STREAM);
        ++t->replies[frame->hd.stream_id];
    }
    return 0;
}

static int close_stream(nghttp2_session *session, int32_t id, uint32_t code, void *data) {
    (void)session;
    struct trace *t = data;
    assert(id == 3 || id == 5 || id == 7);
    assert(code == (id == 7 ? NGHTTP2_REFUSED_STREAM : NGHTTP2_NO_ERROR));
    ++t->closed[id];
    return 0;
}

static void transfer(nghttp2_session *from, nghttp2_session *to) {
    const uint8_t *bytes;
    ssize_t n;
    while ((n = nghttp2_session_mem_send(from, &bytes)) > 0)
        assert(nghttp2_session_mem_recv(to, bytes, (size_t)n) == n);
    assert(n == 0);
}

int main(void) {
    struct trace t = {0};
    nghttp2_session_callbacks *cb;
    nghttp2_session *client, *server;
    assert(nghttp2_session_callbacks_new(&cb) == 0);
    assert(nghttp2_session_server_new(&server, cb, NULL) == 0);
    nghttp2_session_callbacks_set_on_frame_recv_callback(cb, receive);
    nghttp2_session_callbacks_set_on_stream_close_callback(cb, close_stream);
    assert(nghttp2_session_client_new(&client, cb, &t) == 0);
    nghttp2_session_callbacks_del(cb);
    assert(nghttp2_submit_settings(client, 0, NULL, 0) == 0);
    assert(nghttp2_submit_settings(server, 0, NULL, 0) == 0);
    assert(nghttp2_session_set_next_stream_id(client, 3) == 0);
    nghttp2_nv req[] = {FIELD(":method", "POST"), FIELD(":scheme", "https"),
                        FIELD(":authority", "unit.test"), FIELD(":path", "/orders")};
    nghttp2_nv res[] = {FIELD(":status", "201")};
    for (int id = 3; id <= 7; id += 2)
        assert(nghttp2_submit_request(client, NULL, req, 4, NULL, NULL) == id);
    transfer(client, server);
    assert(nghttp2_session_get_last_proc_stream_id(server) == 7);
    assert(nghttp2_submit_response(server, 3, res, 1, NULL) == 0);
    assert(nghttp2_submit_shutdown_notice(server) == 0);
    assert(nghttp2_submit_ping(server, 0, NULL) == 0);
    transfer(server, client);
    assert(t.notices == 1 && t.replies[3] == 1 && t.closed[3] == 1);
    assert(!t.closed[5] && !t.closed[7]);
    assert(!nghttp2_session_check_request_allowed(client));
    puts("first=2147483647 new=no complete=3 open=5,7");
    transfer(client, server); // Includes the PING acknowledgment.
    // The server application never receives request 7.
    assert(nghttp2_submit_goaway(server, 0, 5, NGHTTP2_NO_ERROR, NULL, 0) == 0);
    transfer(server, client);
    assert(t.notices == 2 && t.closed[7] == 1 && !t.replies[7]);
    assert(!t.closed[5]);
    puts("last=5 refused=7 open=5");
    assert(nghttp2_submit_response(server, 5, res, 1, NULL) == 0);
    transfer(server, client);
    assert(t.replies[5] == 1 && t.closed[5] == 1);
    puts("after GOAWAY complete=5");
    nghttp2_session_del(client);
    nghttp2_session_del(server);
}
