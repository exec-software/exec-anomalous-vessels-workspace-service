# ADR 0010 — Stage Reactor view edits with a frame

Accepted 2027-01-01. Extends [ADR 0009](0009-stage-the-two-uniscreen-desks.md).

## Context

A named view can contain cards from different apps. Saving or deleting a
view must leave the current arrangement alone. Restoring both live desks
therefore cannot restore the user's collection of views. The bridge has a
small executable budget and the mailbox is reusable after the first rite.

## Decision

The Ny presenter owns the tree, names and editing gestures. Extend the
existing Rust bridge because it owns the launch mailbox copy and sends
private prefaces before choosing queued or CPU presentation. Keep file
access, validation of the whole collection and commit authority outside
the service.

The supervisor supplies a validated record in mailbox bytes 36–231.
The service copies it at launch, before any rite. ASCII `UVW1` precedes
24 little-endian 64-bit words. Each slot contains a desk snapshot and
right rectangle from ADR 0009 followed by two name words. Display words
18–41 expose this immutable copy. A missing tag yields zeros. Each
name word stores ten six-bit symbols, low bits first. Letters use
1–26, space uses 27 and digits use 29–38. Remaining bits are zero.

| Slot | Display words | Purpose |
| --- | --- | --- |
| 0–1 | 18–25 | Workspace child views |
| 2–3 | 26–33 | Input child views |
| 4 | 34–37 | Workspace project root |
| 5 | 38–41 | Input project root |

`exec_anomalous_vessel_workspace_views_profile(slot, left, right, name0, name1)`
stages one edit. Four zero words clear a slot. Reject a second pending
edit, an unknown slot, invalid desk geometry, a missing first name word
or oversized name words. A return of one means staged. Send the edit
once after any Canvas and Desks prefaces, before the first scene chunk
or row. A queue refusal carries that staged edit through CPU replay.

| Bytes | Little-endian value |
| --- | --- |
| 0–3 | Header size 40 and version 5 as two 16-bit words |
| 4–31 | Zero |
| 32–39 | Body length 42 |
| 40–43 | ASCII `UVS1` |
| 44–47 | Slot as an unsigned 32-bit word |
| 48–79 | Four slot words |
| 80–81 | Zero padding to meet the display rite’s three-byte unit |

## Consequences

Each edit transfers 82 bytes, independent of collection size. A single
edit can affect a sibling when deleting the first child of a pair. The
supervisor validates the resulting collection, compacts that pair and
retains it only after presentation. Roots stay independent. This keeps
the supervisor authoritative for ordering and name uniqueness within
each pair. The ABI remains private to this development desktop.

## Verification

Run the [standalone tests](../../readme.md#compare-a-hosted-renderer).
The desk suite checks tag isolation, launch order, all six patch offsets,
deletion, geometry and name widths. In the assembled desktop save a view
and relaunch. Recall the named composition, then remove the first of two
children and check that its sibling remains under the same app.
