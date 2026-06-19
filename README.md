# xdp-pshred-router

XDP packet router that demultiplexes Constellation/MCP pshred UDP packets by the source identifier in the UDP payload header.

The source identifier is `proposer_index`, which corresponds to Constellation's proposer index `j`.

## Packet Format

The router follows the MCP pshred/shred wire format used by the classroom reference implementation and the Anza MCP protocol spec.

All integers are little-endian and fields are serialized without padding:

| Field | Size | Offset | Used by XDP |
| --- | ---: | ---: | --- |
| `slot` | 8 | 0 | Parsed as part of fixed prefix |
| `proposer_index` | 4 | 8 | Routing key |
| `shred_index` | 4 | 12 | Parsed as part of fixed prefix |
| `commitment` | 32 | 16 | Not needed for routing |
| `shred_data` | `SHRED_DATA_BYTES` | 48 | Not parsed |
| `witness_len` | 1 | variable | Not parsed |
| `witness` | `32 * witness_len` | variable | Not parsed |
| `proposer_sig` | 64 | variable | Not parsed |

The XDP program only needs the first 16 bytes of UDP payload to route.

## Behavior

- Non-IPv4 traffic: `XDP_PASS`
- Non-UDP traffic: `XDP_PASS`
- UDP traffic to a non-configured port: `XDP_PASS`
- Matching UDP traffic with too-short pshred prefix: `XDP_DROP`
- Matching pshred with `proposer_index >= 16`: `XDP_PASS`
- Valid pshred: increment `COUNT[proposer_index]` and redirect via `REDIRECT_MAP[proposer_index]`

## Project Layout

- `xdp-pshred-router-ebpf`: no-std Aya eBPF/XDP program
- `xdp-pshred-router`: userspace loader and stats printer
- `xdp-pshred-router-common`: shared constants and pshred prefix type
- `xtask`: convenience build/run wrapper
- `assets`: veth setup and synthetic pshred traffic generator

## Build

XDP/eBPF must be built and run on Linux. This repository can be edited on macOS, but loading/running the program requires a Linux VM or host with eBPF support.

Install prerequisites on Linux:

```bash
rustup toolchain install stable
rustup component add rust-src --toolchain stable
cargo install bpf-linker
```

Build:

```bash
cargo xtask build
```

## Run Demo

Create the redirect interfaces:

```bash
sudo ./assets/setup-veth.sh
```

Run the router. Use `--skb-mode` if native XDP is unsupported by the interface or VM:

```bash
sudo cargo xtask run -- --iface lo --port 9000 --skb-mode
```

In another shell, generate pshred UDP traffic:

```bash
python3 ./assets/run.py
```

The router prints per-proposer packet counters every 10 seconds:

```text
  Proposer |         0 |         1 | ... |        15 |
        0s |         0 |         0 | ... |         0 |
       10s |     29400 |     29382 | ... |     23461 |
```

Inspect veth counters:

```bash
ip -s link show type veth
```

Clean up:

```bash
sudo ./assets/teardown-veth.sh
```

## Notes

The original Constellation whitepaper pshred tuple is:

```text
(e, c, j, t, i, h, rt, (di, pi), sig_t)
```

This implementation uses the current MCP spec's practical shred wire format:

```text
slot, proposer_index, shred_index, commitment, shred_data, witness_len, witness, proposer_sig
```

For the packet-router task, the essential demux field is the same concept: `proposer_index` is the source/proposer identifier.
