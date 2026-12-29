# ADR 0004 — Carry the guest's GPU virtual ranges with each copy

Accepted 2026-12-28 for the optional QEMU queue.

## Context

[ADR 0003](0003-select-logical-copy-slots.md) sends logical addresses that
the host relocates. The new Vesper profile resolves addresses in Ny inside
the guest. Each chunk must carry the same selected command and the three
GPU ranges it references. Existing CPU, GL, Mesa and logical SDMA queues
need to retain their wire formats.

## Decision

Use the high half of entry word 4 to select profile 6 for SDM2. The
queue-only `exec_anomalous_vesper_radeon_sdma_guest_mode` callback returns
5 for SDM1 or 6 for SDM2 while the packet entry is open, and zero otherwise.
Either profile calls the inspected Ny entry once, after heap setup and
before starting the desktop. Display word 12 remains hosted Radeon (3)
after the selected stream seals successfully.

Extend the existing Rust bridge because it owns the synchronous FFI
callbacks and the copied workspace mailbox. It accepts and frames the
selected stream. Vesper Ny owns address translation and packet construction.
The supervisor and renderer independently validate the request. No
physical address, page-table authority or GPU handle enters the workspace.

SDM1 still seals 16 ordered words. SDM2 requires 40, in two groups of
20. A short stream, excess word, invalid callback index, value outside
the unsigned 32-bit range or failed entry disables the queue. A 16-word
stream in profile 6 cannot select the older protocol.

Repeat this little-endian header extension on every SDM2 chunk. The
original scene fields through byte 27 retain their meanings. The header
size is 124 and the body version remains 2.

| Bytes | Content |
| --- | --- |
| 28–31 | Scene sequence starting at 1 |
| 32–35 | Destination slot, `(sequence - 1) & 1` |
| 36–39 | ASCII `SDM2` |
| 40–71 | Eight COPY_LINEAR words |
| 72–87 | Source descriptor |
| 88–103 | Selected destination descriptor |
| 104–119 | Selected command-page descriptor |
| 120–123 | Zero |

Each descriptor contains the low and high 32-bit halves of a GPU virtual
address, byte length and access (1 for read or 2 for write). Within the
arena at `0x200000000`, the 3 MiB source starts at offset `0x1000`.
The two 3 MiB destinations start at `0x302000` and `0x603000`. The
4 KiB command pages start at `0x904000` and `0x906000`. A scene
contains only the selected slot's destination and command page.

## Consequences

The packet store grows from 64 to 160 bytes. The 84-byte extension
preserves the display rite's three-byte alignment. Up to 327 records
fit a 4,048-byte body and a full scene still needs at most six calls.
Only the final acknowledgement advances the sequence. Empty scenes
consume no slot. Denial or sequence exhaustion retires the queue for
the session. CPU replay remains available after denial.

## Verification

Run the [raster tests](../../readme.md#compare-a-hosted-renderer) for
both stream lengths, incomplete or refused emission, the byte layout
and sequence exhaustion. In the assembled OS, run
`uniscreen-sdma-guest-smoke` without a GPU and both `uniscreen-sdma-smoke`
and `uniscreen-sdma-va-smoke` on the reference host.
