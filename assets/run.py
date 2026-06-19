#!/usr/bin/env python3

import random
import socket
import struct
import time

DEST_IP = "127.0.0.1"
DEST_PORT = 9000

NUM_PROPOSERS = 16
SHRED_DATA_BYTES = 1024
WITNESS_LEN = 8
SHREDS_PER_PROPOSER = 200
BURST_WINDOW_SECS = 10.0


def build_packet(slot: int, proposer_index: int, shred_index: int) -> bytes:
    commitment = bytes(32)
    shred_data = bytes(SHRED_DATA_BYTES)
    witness = bytes(32 * WITNESS_LEN)
    proposer_sig = bytes(64)

    return (
        struct.pack("<QII32s", slot, proposer_index, shred_index, commitment)
        + shred_data
        + struct.pack("B", WITNESS_LEN)
        + witness
        + proposer_sig
    )


def main() -> None:
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    slot = 0

    print(f"sending UDP pshred traffic to {DEST_IP}:{DEST_PORT}")

    while True:
        window_start = time.monotonic()
        sent = 0

        while time.monotonic() - window_start < BURST_WINDOW_SECS:
            burst_proposers = random.randint(4, NUM_PROPOSERS)
            burst_shreds = random.randint(20, SHREDS_PER_PROPOSER)
            burst_sent = 0

            for proposer_index in range(burst_proposers):
                for shred_index in range(burst_shreds):
                    packet = build_packet(slot, proposer_index, shred_index)
                    sock.sendto(packet, (DEST_IP, DEST_PORT))
                    sent += 1
                    burst_sent += 1

            slot += 1
            print(f"slot={slot} burst={burst_sent} total={sent}")
            time.sleep(random.uniform(0.05, 1.5))

        print(f"10s summary: packets={sent} pps={sent / BURST_WINDOW_SECS:.1f}")


if __name__ == "__main__":
    main()
