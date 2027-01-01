# ADR 0009 — Stage both Uniscreen desks with a frame

Accepted 2026-12-31. Extends [ADR 0008](0008-stage-the-canvas-profile.md).

## Context

Moving a card, changing its size or adjusting a split should survive
a workspace relaunch. A change can involve both slots on a desk, and a
switched desk must keep its own arrangement. Restoring just one rectangle
can pair an instrument with a different composition. The six launch
arguments already carry display and Canvas information.

## Decision

Oculus in Ny decides when the user has committed an edit and which
composition to restore. Extend the existing Rust device bridge because
it alone owns the copied mailbox and chooses between a queue submission
and replaying the frame as CPU rows. No new service, storage right or
public rite is introduced.

At launch, read bytes 0–35 of the mailbox once, before the first rite
overwrites them. The record starts with ASCII `UDK1`, followed by four
little-endian 64-bit words. The first pair belongs to desk 0, the second
to desk 1. Each pair contains a packed snapshot followed by the right
rectangle. Ny reads these words at indices 14–17 of
`exec_anomalous_vessel_workspace_display_word`. An absent tag or any
invalid field returns four zero words so Ny can choose its defaults.

| Bits in snapshot | Meaning |
| --- | --- |
| 0–39 | Left rectangle |
| 40–41, 42–43 | Distinct instrument kinds |
| 44–45 | Free, side by side, stacked or full screen |
| 46 | Home holds the stage |
| 47 | Selected slot |
| 48–57 | Divider coordinate |
| 58–63 | Zero |

A rectangle stores x, y, width and height in four successive ten-bit
fields, starting with x at bit zero. The right word has no further
fields. Each card must be at least 235 × 230 and stay inside the
rectangle from (8, 56) to (1016, 712), exclusive at the far edges.
Side by side accepts a divider from 267 through 757. Stacked accepts
314 through 462. The other layouts require a zero divider. Free also
requires the Home bit to be clear.

Ny stages a complete replacement using
`exec_anomalous_vessel_workspace_desks_profile(first, first_right, second, second_right)`.
One means staged. Zero means rejected, preserving any earlier valid
candidate. The last valid call wins. A pending Canvas change goes first.
Each pending change issues one private `display_update` before either
rendering path starts. The desk patch has this exact 76-byte layout.

| Bytes | Value |
| --- | --- |
| 0–1 | Header size 40, little-endian |
| 2–3 | Version 4, little-endian |
| 4–31 | Zero |
| 32–35 | Body length 36, little-endian |
| 36–39 | Zero |
| 40–75 | The same `UDK1` record used for launch |

A failed preface withdraws the service. An accepted candidate awaits
the supervisor's confirmation of the complete presented frame. A queue
refusal falls back to CPU rows without repeating either preface.

## Consequences

An edit costs one extra rite. Unchanged frames carry no extra data.
The format is tied to the current two-desk, two-slot, 1024 × 768
Uniscreen. Supporting other shapes or dimensions requires a compatible
format decision. The launch seed includes neither undo history nor
intermediate drag frames.

## Verification

Run the [standalone checks](../../readme.md#compare-a-hosted-renderer).
They check exact transport bytes, all divider values and stage choices,
both desks, invalid bounds and the all-or-none launch rule. In the
assembled guest, resize one card, switch desks, move another card, then
return to the shell and launch `desktop`. Check the arrangements on
both desks. Repeat with a queue refusal on release and verify only one
edit reaches the supervisor.
