"""Run a private JetStream, discard a publish reply, then crash a consumer."""
import asyncio
import json
import os
from pathlib import Path
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time

import nats
from nats.js.api import ConsumerConfig, StorageType
from outbox import credit, mark_sent, pending, place, setup


async def receive(js, stream):
    sub = await js.pull_subscribe(stream, durable="rewards", stream=stream,
                                  config=ConsumerConfig(ack_wait=1.0))
    msg, = await sub.fetch(1, timeout=6)
    return msg


async def consume_once(url, stream):
    client = await nats.connect(url, allow_reconnect=False)
    msg = await receive(client.jetstream(), stream)
    assert (msg.metadata.sequence.stream, msg.metadata.num_delivered) == (1, 1)
    credit(sqlite3.connect("rewards"), *json.loads(msg.data))
    os._exit(73)  # The credit committed. The consumer has sent no acknowledgment.


async def scenario(url, root, stream, first, dedup=False):
    client = await nats.connect(url, allow_reconnect=False)
    js = client.jetstream()
    await js.add_stream(name=stream, subjects=[stream], storage=StorageType.FILE,
                        duplicate_window=120)
    path = root / stream
    path.mkdir()
    orders = sqlite3.connect(path / "orders")
    rewards = sqlite3.connect(path / "rewards")
    setup(orders, rewards)
    place(orders)
    event = pending(orders)
    payload = json.dumps(event).encode()
    headers = {"Nats-Msg-Id": event[0]} if dedup else {}
    if first == "confirmed":
        ack = await js.publish(stream, payload)
        assert ack.seq == 1 and ack.stream == stream
        # Discard local progress before recording the confirmation.
    elif first == "lost":
        # A fresh address with no subscriber discards the server's publish reply.
        await client.publish(stream, payload, reply=client.new_inbox(), headers=headers)
        await client.flush()
        for _ in range(50):
            if (await js.stream_info(stream)).state.messages == 1:
                break
            await asyncio.sleep(0.02)
        assert (await js.get_msg(stream, seq=1)).data == payload
    orders.close()
    orders = sqlite3.connect(path / "orders")
    assert pending(orders) == ("E42", 7)
    retry = json.dumps(pending(orders)).encode()
    ack = await js.publish(stream, retry, headers=headers)
    assert ack.stream == stream and bool(ack.duplicate) == (first == "lost" and dedup)
    mark_sent(orders, event[0])
    assert pending(orders) is None
    copies = (await js.stream_info(stream)).state.messages
    assert copies == (2 if first and not dedup else 1)
    child = await asyncio.create_subprocess_exec(
        sys.executable, Path(__file__).resolve(), url, stream, cwd=path)
    try:
        assert await asyncio.wait_for(child.wait(), 12) == 73
    finally:
        if child.returncode is None:
            child.kill()
            await child.wait()
    assert list(rewards.execute("SELECT total FROM balance")) == [(7,)]
    deliveries = [(1, 1)]
    for _ in range(copies):
        msg = await receive(js, stream)
        deliveries.append((msg.metadata.sequence.stream, msg.metadata.num_delivered))
        assert msg.data == payload
        credit(rewards, *json.loads(msg.data))
        await msg.ack_sync()
    assert sorted(deliveries) == [(1, 1), (1, 2)] + ([(2, 1)] if copies == 2 else [])
    info = await js.consumer_info(stream, "rewards")
    assert info.num_ack_pending == info.num_pending == 0
    # The independent expectation comes from the business rows, not the inbox.
    expected = 7 * orders.execute("SELECT count(*) FROM orders").fetchone()[0]
    total, = rewards.execute("SELECT total FROM balance").fetchone()
    assert total == expected == 7
    assert list(rewards.execute("SELECT * FROM inbox")) == [("E42", 7)]
    print(stream, "copies", copies, "sequence/attempt", deliveries, "points", total)
    orders.close()
    rewards.close()
    await client.close()


async def run(server, root):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    url = f"nats://127.0.0.1:{port}"
    with (root / "log").open("w+") as log:
        child = subprocess.Popen([server, "-js", "-sd", root / "data", "-a", "127.0.0.1",
                                  "-p", str(port)], stdout=log, stderr=log)
        try:
            for _ in range(100):
                if child.poll() is not None:
                    raise RuntimeError("server stopped")
                try:
                    with socket.create_connection(("127.0.0.1", port), 0.1):
                        break
                except OSError:
                    time.sleep(0.03)
            else:
                raise TimeoutError("broker unavailable")
            await scenario(url, root, "BEFORE_SEND", None)
            await scenario(url, root, "LOST_REPLY", "lost")
            await scenario(url, root, "UNMARKED", "confirmed")
            await scenario(url, root, "WITH_ID", "lost", dedup=True)
        except BaseException:
            log.seek(0)
            print(log.read(), file=sys.stderr)
            raise
        finally:
            child.terminate()
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions")
    if len(sys.argv) == 3:
        asyncio.run(consume_once(*sys.argv[1:]))
    else:
        with tempfile.TemporaryDirectory() as directory:
            asyncio.run(run(sys.argv[1], Path(directory)))
