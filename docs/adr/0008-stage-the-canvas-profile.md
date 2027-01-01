# ADR 0008 — Stage the Canvas profile with the next frame

Accepted 2026-12-31. Extends [ADR 0007](0007-record-ember-tide-palettes.md).

## Context

Leaving the desktop retires the workspace service. On the next launch
the user should see the last applied Canvas choices. The supervisor
can retain those choices across launches, but a preview, interrupted
frame or animation tick must never replace them. CPU rows and queued
scenes need the same handoff.

## Decision

Ny reads the launch profile with
`exec_anomalous_vessel_workspace_display_word(11)`. This is the unsigned
high half of the sixth launch argument. Zero means no profile. The low
half still reports the display probe state.

On applying changed settings, Ny calls
`exec_anomalous_vessel_workspace_canvas_profile(profile)`. The service
returns one for a staged word. An invalid call returns zero and leaves
any earlier valid choice in place. The last valid choice wins before
the next present.

| Bits | Meaning |
| --- | --- |
| 31–16 | Tag `0x4341` |
| 15 | Light theme |
| 14 | Motion enabled |
| 13–12 | Source 0 plain, 1 field or 2 Ember tide |
| 11–10 | Palette 0 Copper, 1 Lagoon or 2 Iris |
| 9–1 | Phase 0–511 |
| 0 | Reserved, must be zero |

The next present consumes the staged word once before either a queued
scene or the first CPU row. It sends one private `display_update` with
a 49-byte `display_patch`. All numeric fields are little-endian.

| Bytes | Value |
| --- | --- |
| 0–1 | Header size 40 |
| 2–3 | Version 3 |
| 4–31 | Zero |
| 32–35 | Body length 9 |
| 36–39 | Zero |
| 40–43 | ASCII `UCAP` |
| 44–47 | Profile word |
| 48 | Zero padding for the display channel’s three-byte alignment |

The bridge requires a checked, empty OK reply. The supervisor holds the
word until the frame completes. A refused scene can still replay on CPU
without a second preface. A refused preface withdraws the service just
like a failed row.

## Consequences

Applying changes costs one extra rite. Ordinary redraws need none.
The workspace gains no storage rights. Session retention ends at reboot.
The private protocol requires a matching supervisor when Ny stages a
change. Existing callers that never stage a profile send the same frames
as before.

## Verification

Run the [standalone tests](../../readme.md#compare-a-hosted-renderer).
They cover every low-half value, invalid tags, truncation, exact packet
bytes and the existing scene and fallback paths. In the assembled guest,
apply a Canvas change, leave for the shell and run `desktop` again.
Check both CPU and queued paths. Confirm an abandoned preview does not
replace the last applied choice and a refused scene replays only once.
