# ADR 0006 — Replay the Ember tide canvas on CPU and GPU

Accepted 2026-12-30 for the Uniscreen workspace service.

## Context

A hosted renderer can retire during any frame. An animated background
needs enough information in the immutable display list for the workspace
to reproduce that same frame on CPU. Recording a screen of pixels would
exceed the private list budget. Relying on the renderer's clock would
advance the animation during replay.

## Decision

Ny owns the source choice, animation phase, motion policy and theme.
The private `exec_anomalous_vessel_workspace_ember_tide(phase, light)`
import records one opaque background in the existing Rust rasterizer.
The Rust implementation belongs with the other row primitives because
this rasterizer also serves as Vesper's independent reference for every
pixel. It has no clock, device access or retained bitmap.

Use tag 4 in the existing [12-byte record](0002-stream-uniscreen-scenes.md).
The first signed 16-bit field carries a phase from 0 through 511 and the
second a theme bit, dark 0 or light 1. The remaining coordinates and RGB
bytes must be zero. The local constructor wraps phase and clamps the
theme. The queue decoder reconstructs the command and requires an exact
byte match, so out-of-range inputs cannot alias valid records.

Allow Ember tide only at primitive index zero in the implicit base.
Check placement when recording, before sending the first chunk and when
decoding. An explicit layer starting at zero cannot contain the shader.
Other primitives follow the usual layer and blur rules.

## Consequences

The shader needs one command and no new frame storage. Its integer
waveforms, fixed phase and screen-anchored rounding let CPU and GPU
produce the same RGB8 pixels through renderer withdrawal. CPU replay
does more per-pixel work than a plain fill. Only the built-in effect is
available through this import. It cannot carry user code or arbitrary
shader parameters. A host must understand tag 4 to accept a scene using
this source.

## Verification

Run the [standalone raster tests](../../readme.md#compare-a-hosted-renderer)
to check complete row replacement, phase wrap, both themes, foreground
clipping, malformed records and late or duplicate commands. In an
assembled Anomalous image, exercise Ember tide with the CPU, the
Radeon queue and the Mesa reference. Compare matching phases, then
retire the queue and check for a continuous image on CPU.
