#!/usr/bin/env bash
# Requires Linux, unprivileged user namespaces, iproute2 and Python 3.
set -eu
cd "$(dirname "$0")"
for mode in filtered delivered; do
  # Every trial gets a fresh route cache and a private /run/netns.
  unshare --user --map-root-user --net --mount --propagation private bash -se -- "$mode" <<'LAB'
set -eu
mount -t tmpfs tmpfs /run
mkdir -p /run/netns
ip netns add router
ip netns add peer
ip link add name a type veth peer name ra netns router
ip -n router link add name rb type veth peer name b netns peer
ip addr add 192.0.2.1/30 dev a
ip link set dev a mtu 1650 up
ip -n router addr add 192.0.2.2/30 dev ra
ip -n router link set dev ra mtu 1650 up
ip -n router addr add 198.51.100.1/30 dev rb
ip -n router link set dev rb mtu 1500 up
ip -n peer addr add 198.51.100.2/30 dev b
ip -n peer link set dev b mtu 1500 up
ip route add default via 192.0.2.2
ip -n peer route add default via 198.51.100.1
ip netns exec router sysctl -qw net.ipv4.ip_forward=1
if [ "$1" = filtered ]; then
  ip netns exec router tc qdisc add dev ra clsact
  ip netns exec router tc filter add dev ra egress protocol ip flower ip_proto icmp type 3 code 4 action drop
fi
ip netns exec peer python3 linux-path.py receive &
receiver=$!
trap 'kill "$receiver" 2>/dev/null || true; wait "$receiver" 2>/dev/null || true' EXIT
python3 linux-path.py "$1"
if [ "$1" = filtered ]; then
  ip netns exec router tc -s filter show dev ra egress
fi
LAB
done
