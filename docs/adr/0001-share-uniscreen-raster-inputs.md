# ADR 0001 — Share Uniscreen raster inputs with Linux renderers

Accepted 2026-12-28.

## Context

Comparing a second renderer with Uniscreen requires the same recorded
commands, clipping, glyph coverage and gradient table. Recovering these
from a finished frame loses the fractional area under each glyph and the
order in which overlapping shapes contributed to the result.

## Decision

On Linux, expose a read-only visitor over the caller's display list. The
implicit base is group zero. The 24 explicit groups keep their original
indices, including empty groups. A command carries its group's half-open
clip and opacity, followed by its tag, four signed fields and RGB colour.
The fields retain their packed representation, including gradient opacity.
The visitor returns the first foreground group only when a blur has an
actual group after it.

Both renderers use the same outline scan converter. The callback receives
the first visible pixel column and a borrowed row of coverage values from
0 to 16,000. Blend each channel before rounding to RGB8. The hosted renderer
can also read the exact 193-entry Q15 gradient table.

## Consequences

The Linux renderer depends on this revision's command encoding. Pin both
renderers for comparison. The visitor allocates no storage and grants no
access to the guest framebuffer or a device. The freestanding target keeps
the existing row interface and has no command export.

## Verification

Run the [standalone tests](../../readme.md#compare-a-hosted-renderer) for
group boundaries, clipped outlines, packed gradients and table values.
Build the guest with the same Ny object and runtime before and after this
change. Compare the service size and run `./djinn run -- uniscreen-smoke`
from the assembled Anomalous root to check the guest output.
