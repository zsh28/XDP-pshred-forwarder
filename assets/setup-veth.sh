#!/usr/bin/env bash
set -euo pipefail

for i in $(seq 0 15); do
  ip link delete "veth${i}" 2>/dev/null || true
  ip link add "veth${i}" type veth peer name "veth${i}_peer"
  ip link set "veth${i}" up
  ip link set "veth${i}_peer" up
done

ip link show type veth
