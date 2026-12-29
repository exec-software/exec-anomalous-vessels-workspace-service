# ADR 0003 — Select logical Radeon copy slots in the guest

Accepted 2026-12-28 for the optional QEMU queue.

## Context

The [scene transport](0002-stream-uniscreen-scenes.md) lets the workspace
request a frame from a hosted renderer. To direct the readback from the
guest, we need to bind one copy to the entire scene. A scene can span
multiple calls, and any call can be denied. The workspace has no authority
over device mappings or physical submission.

## Decision

The `uniscreen_queue` build links the inspected Vesper Ny object between
the desktop object and the pinned freestanding runtime. The high half of
entry word 4 selects private mode 5 for SDMA. Only this mode calls
`exec_anomalous_vesper_radeon_sdma_guest` after heap setup. Its Ny context
finishes before the desktop entry starts. Modes 3 and 4 retain the original
40-byte header and entry behavior.

The service accepts exactly 16 consecutive unsigned 32-bit words from Ny
through `exec_anomalous_vesper_radeon_sdma_guest_emit`. A successful return
and a complete stream seal the two eight-word packets for this session.
The existing Rust bridge handles the ordered callback and copied mailbox
bytes. Vesper Ny owns packet construction. Invalid order, an excess word,
an out-of-range value, a short stream or a nonzero return leaves the desk
on CPU. A sealed queue reports hosted Radeon (3) at display word 12.

Use version 2 of the existing private display body. The 76-byte header
leaves room for 331 records. The existing Rite gate checks the suffix
after byte 40 in three-byte units. A 36-byte extension and 12-byte
records preserve that rule. Fields through byte 27 keep
their prior meanings. Repeat the following little-endian extension on every
chunk of the scene.

| Byte range | Content |
| --- | --- |
| 28–31 | Scene sequence starting at 1 |
| 32–35 | Destination slot, `(sequence - 1) & 1` |
| 36–39 | ASCII `SDM1` |
| 40–71 | Selected logical copy packet |
| 72–75 | Zero |

The logical source is `0x10000000`. The destinations are `0x20000000`
and `0x20400000`. These values identify roles in a fixed 3 MiB copy.
The supervisor and renderer validate the request. The renderer supplies
its own private device addresses. The service receives no GPU mapping,
driver handle or new rite.

## Consequences

The workspace keeps 64 bytes of packet data and sends at most six chunks
per scene. Only the final acknowledgement advances the sequence. Empty
lists use CPU rows and consume no slot. Denial retires the queue before
replaying the unchanged scene on CPU. After accepting the last 32-bit
sequence, subsequent scenes use CPU rows. No sequence wraps or restarts
within the session. This still permits only one outstanding scene.

## Verification

Run the [standalone raster tests](../../readme.md#compare-a-hosted-renderer)
to check ordered startup, failed and partial emission, slot alternation,
chunk boundaries, refusal, exhaustion and the prior scene layout. Verify
the ordinary desktop link excludes the extra object. In the assembled OS,
run `./djinn run -- uniscreen-sdma-smoke` on the reference host and compare
both accepted and replayed scenes with the CPU desktop.
