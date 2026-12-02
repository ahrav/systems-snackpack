"""IPv4-in-IPv4 probes through a Linux router in disposable namespaces."""

import os
import select
import socket
import struct
import sys
import time

SOURCE = "192.0.2.1"
PEER = "198.51.100.2"
ACK_PORT = 32000
INNER_ADDRS = socket.inet_aton("10.0.0.1") + socket.inet_aton("10.0.0.2")


def inner_packet(payload):
    udp = struct.pack("!4H", 1234, 4321, 8 + len(payload), 0) + payload
    header = struct.pack("!BBHHHBBH", 0x45, 0, 20 + len(udp), 1, 0x4000,
                         64, socket.IPPROTO_UDP, 0) + INNER_ADDRS
    total = sum(struct.unpack("!10H", header))
    while total >> 16:
        total = (total & 65535) + (total >> 16)
    return header[:10] + struct.pack("!H", ~total & 65535) + header[12:] + udp


def receive():
    packets = socket.socket(socket.AF_INET, socket.SOCK_RAW, socket.IPPROTO_IPIP)
    reply = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    open("/run/peer-ready", "x").close()
    while True:
        wire = packets.recv(65535)
        # Both IP headers have no options. Confirm DF and the actual received bytes.
        assert wire[0] == 0x45 and int.from_bytes(wire[6:8], "big") & 0x4000
        payload = wire[48:]
        assert wire[20:] == inner_packet(payload)
        reply.sendto(payload[:8] + struct.pack("!H", len(wire)), (SOURCE, ACK_PORT))


def probe_path(mode):
    for _ in range(200):
        if os.path.exists("/run/peer-ready"):
            break
        time.sleep(0.01)
    else:
        raise RuntimeError("receiver setup timed out")

    raw = socket.socket(socket.AF_INET, socket.SOCK_RAW, socket.IPPROTO_IPIP)
    raw.setsockopt(socket.IPPROTO_IP, 10, 2)  # Linux IP_MTU_DISCOVER, IP_PMTUDISC_DO
    raw.connect((PEER, 0))
    acks = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    acks.bind((SOURCE, ACK_PORT))
    icmp = socket.socket(socket.AF_INET, socket.SOCK_RAW, socket.IPPROTO_ICMP)

    def probe(size):
        token = os.urandom(8)
        raw.send(inner_packet(token + bytes(size - len(token))))
        ready, _, _ = select.select([acks, icmp], [], [], 0.35)
        if acks in ready:
            data, addr = acks.recvfrom(128)
            assert addr[0] == PEER and data[:8] == token
            wire_size, = struct.unpack("!H", data[8:])
            assert wire_size == size + 48
            return "ACK"
        if icmp in ready:
            data = icmp.recv(65535)
            # Router-generated IPv4 error, including the quoted outer IP header.
            assert data[20:22] == bytes([3, 4]) and data[26:28] == struct.pack("!H", 1500)
            assert data[37] == socket.IPPROTO_IPIP and data[40:48] == (
                socket.inet_aton(SOURCE) + socket.inet_aton(PEER))
            assert int.from_bytes(data[30:32], "big") == size + 48
            return "ICMP MTU 1500"
        return "silence"

    sizes = [64, 1452, 1472] if mode == "delivered" else [64, 1452, 1453, 1472, 1472, 64]
    for size in sizes:
        result = probe(size)
        print(mode, size, result, flush=True)
        expected = "ACK" if size <= 1452 else (
            "silence" if mode == "filtered" else "ICMP MTU 1500")
        assert result == expected

    if mode == "filtered":
        low, high = 1200, 1472
        assert probe(low) == "ACK"
        while low < high:
            mid = (low + high + 1) // 2
            if probe(mid) == "ACK":
                low = mid
            else:
                high = mid - 1
        print("kernel path largest confirmed payload:", low)
        assert low == 1452


if __name__ == "__main__":
    if sys.argv[1] == "receive":
        receive()
    else:
        probe_path(sys.argv[1])
