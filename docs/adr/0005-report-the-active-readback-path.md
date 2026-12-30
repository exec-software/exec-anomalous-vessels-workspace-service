# ADR 0005 — Report the active readback path to Ny

Accepted 2026-12-30 for the Uniscreen workspace service.

## Context

Display word 12 identifies the provider. Hosted Radeon reports 3 for
OpenGL and both copy profiles. Reading the original launch profile would
also leave Ny showing an active copy path if sealing failed or the host
refused a later scene.

## Decision

Add private display word 13 to the existing Rust bridge, which owns
the live queue. Ny controls presentation of this status. Keep word 12,
packet formats, submission checks and permissions unchanged.

Return 3 for Radeon OpenGL and 4 for the Mesa reference. Return 5 for
SDM1 or 6 for SDM2 only after a successful seal. A missing queue, unknown
profile, incomplete stream or failed seal reports 0. Only an explicit
denial or exhaustion of the copy generation counter can retire an active
queue and produce 7. Ignore 7 in the launch profile. A retired queue has
no provider and cannot submit another scene.

## Consequences

The desktop can distinguish local CPU startup from CPU recovery without
keeping a second history of queue state. The value describes the next
presentation and gives no evidence of a completed GPU operation. A denied
scene replays its immutable list immediately, so the new status becomes
visible on the next Ny paint. At counter exhaustion the last accepted
frame stands and subsequent frames use CPU rows.

## Verification

Run the [standalone tests](../../readme.md#compare-a-hosted-renderer).
They exercise all four active profiles, rejected launch values, partial
and failed seals, stale callbacks, denial, generation exhaustion and a
fresh session. Build the guest with both `uniscreen` and `uniscreen_queue`
separately to check that the CPU-only build keeps the zero fallback.
