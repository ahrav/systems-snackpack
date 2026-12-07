"""Two local gRPC hops. Both unary calls carry bytes. Run with grpcio 1.76.0."""
import argparse
import json
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack

import grpc


class Job:
    def __init__(self, mode):
        self.mode = mode
        self.queued = threading.Event()
        self.active = threading.Event()
        self.notice = threading.Event()
        self.released = threading.Event()
        self.gateway_done = threading.Event()

    def cancel_price(self):
        self.notice_ns = time.monotonic_ns()
        self.notice.set()


def serve(stack, handler):
    pool = stack.enter_context(ThreadPoolExecutor(max_workers=4))
    server = grpc.server(pool)
    method = grpc.unary_unary_rpc_method_handler(handler)
    server.add_generic_rpc_handlers((grpc.method_handlers_generic_handler("Quote", {"Get": method}),))
    port = server.add_insecure_port("127.0.0.1:0")
    server.start()
    stack.callback(lambda: server.stop(0).wait(5))
    channel = stack.enter_context(grpc.insecure_channel(f"127.0.0.1:{port}"))
    grpc.channel_ready_future(channel).result(timeout=5)
    return channel.unary_unary("/Quote/Get")


def exercise(policy, phases):
    jobs = {}

    def price(key, ctx):
        job = jobs[key]
        job.leaf_remaining = ctx.time_remaining()
        if not ctx.add_callback(job.cancel_price):
            job.cancel_price()
        job.active.set()
        try:
            if job.mode == "ok":
                return b"42"
            if policy == "wake":
                if not job.notice.wait(5):
                    raise TimeoutError("no price termination")
            else:
                limit = time.monotonic() + 5
                while not job.notice.is_set():
                    if time.monotonic() >= limit:
                        raise TimeoutError("no price termination")
                    time.sleep(0.008)
            return b""
        finally:
            job.release_ns = time.monotonic_ns()
            job.released.set()

    with ExitStack() as stack:
        call_price = serve(stack, price)

        def gateway(key, ctx):
            job = jobs[key]
            terminated = threading.Event()
            try:
                if not ctx.add_callback(terminated.set):
                    terminated.set()
                job.entry_budget = ctx.time_remaining()
                job.queued.set()
                # An interruptible wait models a gateway admission queue.
                if terminated.wait(5 if job.mode == "queued" else 0.030):
                    ctx.abort(grpc.StatusCode.CANCELLED, "caller left in queue")
                remaining = ctx.time_remaining()
                cap = 0.080 if job.mode == "expire" else 4.0
                job.offer = min(cap, remaining - 0.100)
                if job.offer <= 0:
                    ctx.abort(grpc.StatusCode.DEADLINE_EXCEEDED, "reply reserve exhausted")
                child = call_price.future(key, timeout=job.offer)
                # The parent can end in the interval between dispatch and registration.
                if not ctx.add_callback(child.cancel):
                    child.cancel()
                try:
                    return child.result()
                except grpc.FutureCancelledError:
                    ctx.abort(grpc.StatusCode.CANCELLED, "child cancelled")
                except grpc.RpcError as exc:
                    ctx.abort(exc.code(), exc.details())
            finally:
                job.gateway_done.set()

        get_quote = serve(stack, gateway)

        def start(mode, timeout=3):
            key = str(len(jobs)).encode()
            job = jobs[key] = Job(mode)
            return job, get_quote.future(key, timeout=timeout)

        job, call = start("ok")
        assert call.result(timeout=5) == b"42" and job.active.is_set()
        # Allow for gRPC timeout encoding granularity on the second connection.
        assert 0 < job.offer <= job.entry_budget - 0.125
        assert 0 < job.leaf_remaining <= job.offer + 0.020

        job, call = start("expire")
        assert call.code() == grpc.StatusCode.DEADLINE_EXCEEDED
        assert job.active.is_set() and job.released.wait(2)

        job, call = start("queued")
        assert job.queued.wait(2) and call.cancel()
        assert job.gateway_done.wait(2) and not job.active.is_set()

        job, call = start("reserve", timeout=0.100)
        assert call.code() == grpc.StatusCode.DEADLINE_EXCEEDED
        assert job.gateway_done.wait(2) and not job.active.is_set()

        samples = []
        for phase in phases:
            job, call = start("abandon")
            assert job.active.wait(2)
            time.sleep(phase / 1000)
            abandon_ns = time.monotonic_ns()
            assert call.cancel()
            assert job.released.wait(1) and job.gateway_done.wait(1)
            assert abandon_ns <= job.notice_ns <= job.release_ns
            samples.append(dict(phase_ms=phase, signal_ms=(job.notice_ns-abandon_ns)/1e6,
                                cleanup_ms=(job.release_ns-job.notice_ns)/1e6,
                                total_ms=(job.release_ns-abandon_ns)/1e6))
    print(json.dumps(dict(policy=policy, grpc=grpc.__version__, controls=4, samples=samples)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("policy", choices=("wake", "poll"))
    parser.add_argument("phase", type=int, nargs="*", default=[0, 2, 4, 6])
    args = parser.parse_args()
    exercise(args.policy, args.phase)
