#!/usr/bin/env bash
set -euo pipefail

for i in $(seq 0 15); do
  ip link delete "veth${i}" 2>/dev/null || true
done
