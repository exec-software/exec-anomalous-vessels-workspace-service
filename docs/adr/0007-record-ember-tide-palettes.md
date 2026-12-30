# ADR 0007 — Record the Ember tide palette with each frame

Accepted 2026-12-30. Extends [ADR 0006](0006-replay-the-ember-tide-canvas.md).

## Context

The desktop can change the colours of Ember tide without changing the
theme or restarting the animation. If a renderer retires, the CPU needs
the exact palette chosen for the frame already in flight.

## Decision

Ny chooses the palette. Keep the existing two-argument Copper constructor
and workspace import. Add `primitive::ember_tide_palette` and the private
`exec_anomalous_vessel_workspace_ember_tide_palette(phase, light, palette)`
import. Both constructors record a single tag 4 primitive in the implicit
base, before every other primitive or explicit layer.

Use the third signed little-endian field in the existing 12-byte record.

| Bytes | Field | Canonical value |
| --- | --- | --- |
| 0–1 | x | Phase 0–511 |
| 2–3 | y | Theme 0 dark or 1 light |
| 4–5 | end | Palette 0 Copper, 1 Lagoon or 2 Iris |
| 6–7 | bottom | Zero |
| 8–10 | RGB | Three zero bytes |
| 11 | tag | 4 |

A local call with an unsupported palette uses Copper. Queue decoding
still requires canonical bytes. An invalid palette, including a negative
value or a nonzero high byte, fails before the host paints the scene.

The existing Rust row renderer selects one of six RGB coefficient sets
per scanline. Each channel combines a base level multiplied by 256 with
signed weights for the edge, glow, middle and cool terms. All palettes
share the geometry, phase, rounding and final clamping. Vesper implements
the same integer calculation independently.

## Consequences

Copper keeps its original bytes and pixels. The new colours need a host
that understands the extended record. Older hosts reject a nonzero
palette using the existing canonical check. This leaves the guest able
to replay the pending frame on CPU after a refusal. A fixed palette set
requires coordinated updates to both renderers, but keeps the public
interface and memory budget unchanged.

## Verification

Run the [standalone tests](../../readme.md#compare-a-hosted-renderer)
to check all six colour combinations, phase wrap, legacy Copper records,
palette round trips and rejected encodings. In the assembled desktop,
compare the CPU and Vesper frames at matching phases in each theme and
check that the selected colours survive queue retirement.
