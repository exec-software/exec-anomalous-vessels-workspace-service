# Anomalous workspace service

This pre-alpha service presents the desktop workspace and the Ny Uniscreen
guest in [Anomalous](https://github.com/exec-software/exec-anomalous).
By default the guest composites its scene on the CPU and sends RGB rows to the kernel.
The service mounts at `vessels/workspace-service`.

## Paint an Ember tide background

The [Ember tide canvas](docs/adr/0006-replay-the-ember-tide-canvas.md)
is a built-in procedural background. Ny supplies the phase, theme and
[palette](docs/adr/0007-record-ember-tide-palettes.md). The original
two-argument import selects Copper. The palette import also supports
Lagoon and Iris. Palette selection leaves the animation phase unchanged.
The workspace records one primitive before the first layer. Vesper can
paint it on the GPU and the workspace can replay the same phase in
RGB8 rows if the renderer retires.

A hosted recorder calls `composition::accepts(index, &op)` before
appending each primitive. Tag 4 can appear only at index zero on the
implicit base. The queue validates both its placement and encoding.

## Restore Canvas settings in the same session

On launch, Ny reads the [Canvas profile](docs/adr/0008-stage-the-canvas-profile.md)
with `exec_anomalous_vessel_workspace_display_word(11)`. Zero means the
desktop should use its defaults. When the user applies changed settings,
call `exec_anomalous_vessel_workspace_canvas_profile(profile)` before
presenting the new frame. One means staged and zero means invalid.
Skip this call for previews and animation ticks.

The service sends one private preface before the frame on either rendering
path. A matching supervisor retains the profile after successful presentation
so the next `desktop` command can restore it. The QEMU launcher can
optionally seed a fresh boot from a host profile.

## Restore both Uniscreen desks

The workspace copies the [two-desk launch record](docs/adr/0009-stage-the-two-uniscreen-desks.md)
before using the mailbox for its first rite. Ny reads the two pairs of
snapshot and right rectangle at display words 14–17. Four zeros select
the default arrangement. An invalid record discards both pairs.

After a committed change, Ny calls
`exec_anomalous_vessel_workspace_desks_profile(first, first_right, second, second_right)`.
One means staged. Zero leaves the previous candidate intact. The service
sends the record once before the next frame, even when a refused GPU
scene must replay on the CPU. Canvas settings are staged independently.

## Restore named Reactor views

The [Views record](docs/adr/0010-stage-reactor-view-edits.md) keeps a project
root and two child views for each built-in application. Display words
18–41 supply the six slots at launch. Each slot holds a desk snapshot,
its right rectangle and two packed name words. An empty slot has four
zeros. Opening the desktop leaves each saved view available for recall.

Ny stages one change per frame with
`exec_anomalous_vessel_workspace_views_profile(slot, left, right, name0, name1)`.
Use four zero words to clear a slot. A return of one means the next
presentation will carry the request. Only the supervisor can confirm
the updated collection. The workspace service never opens a profile file.

## Read the last presented scene

Ny can read [scene usage](docs/adr/0011-report-presented-scene-usage.md)
through `exec_anomalous_vessel_workspace_display_word(index)`. Word 42
counts primitives and word 43 counts explicit layers. For either word,
divide by 65,536 to get the integer capacity and take the remainder to
get the number of slots used. Current limits are 1,792 primitives and
24 explicit layers. The implicit base consumes no layer slot.

Zero means no reading is available yet. Both words start at zero on
each launch and change together after the last acknowledgement for a
queued scene or CPU frame. Reading them never requests another frame.
They describe the desktop's display list. CPU load, memory pressure and
GPU utilization require separate measurements.

## Present a scene through QEMU

Build the workspace service with `uniscreen_queue` in an assembled image
with the matching private display handler. This feature includes `uniscreen`.
The guest asks the selected host renderer to paint the current display list.
Ny can read the active provider at `exec_anomalous_vessel_workspace_display_word(12)`.
Values 3 and 4 identify hosted Radeon and the Mesa reference respectively.
Zero means CPU rows. The guest remains on CPU when the kernel has no provider.

For a more detailed [readback status](docs/adr/0005-report-the-active-readback-path.md),
read `exec_anomalous_vessel_workspace_display_word(13)` on each Ny paint.
This describes the path available for the next presentation.

| Word 13 | Word 12 | Path |
| --- | --- | --- |
| 0 | 0 | Local CPU rows, unknown profile or unsealed queue |
| 3 | 3 | Radeon OpenGL |
| 4 | 4 | Mesa reference OpenGL |
| 5 | 3 | Radeon with sealed SDM1 logical copies |
| 6 | 3 | Radeon with sealed SDM2 guest GPU virtual ranges |
| 7 | 0 | CPU rows after an active queue retired |

A refused scene replays unchanged on the CPU. The next Ny paint sees
the change. Neither word authorizes submission or confirms a completed copy.

On the reference 8060S, the guest can select a [logical copy](docs/adr/0003-select-logical-copy-slots.md)
or use [guest GPU virtual addresses](docs/adr/0004-carry-guest-gpu-virtual-ranges.md).
The latter carries the selected packet and its three mapping descriptors
on every scene chunk. Both profiles report hosted Radeon to the desktop.
Linux owns the physical mappings and submission. A refusal retires the
queue and the service renders the pending scene locally.

The [queue contract](docs/adr/0002-stream-uniscreen-scenes.md) covers the
record order and the response to a provider denial. Linux hosts can call
`composition::decode_scene(ops, layers, blur, records)` after checking and
assembling the chunks. The decoder takes the record bytes without packet
headers. Run the standalone tests below to check both ends of the encoding.

## Compare a hosted renderer

On Linux, a renderer can include [the raster module](src/uniscreen_raster.rs)
and use `composition::visit` to read each command and its layer in paint
order. The return value identifies the first group after a backdrop blur,
if active. Use `glyph_coverage` for clipped glyph rows in units of 1/16,000
of a pixel and `gradient_roots` for the Q15 distance table. Compare the
result with `composition::rows` on the same commands.

The [host interface](docs/adr/0001-share-uniscreen-raster-inputs.md)
requires no GPU access. Run its tests from a standalone checkout using
the [Anomalous Rust toolchain](https://github.com/exec-software/exec-anomalous/blob/main/rust-toolchain.toml).

```sh
mkdir -p target
rustc --edition 2024 --test -D warnings src/uniscreen_canvas.rs -o target/canvas-tests
target/canvas-tests
rustc --edition 2024 --test -D warnings src/uniscreen_desks.rs -o target/desks-tests
target/desks-tests
rustc --edition 2024 --test -D warnings src/uniscreen_raster.rs -o target/raster-tests
target/raster-tests
```

## Build and test

Run `./setup.sh --components` in the Anomalous root to fetch the reviewed
revisions. The root supplies the workspace, toolchain selection and integration
targets. Make changes in a standalone clone. To verify a reviewed revision,
select its commit in the Anomalous source inventory and mount, then run the
following commands from the mounted directory.

```sh
../../djinn run -- workspace-image
../../djinn run -- workspace-smoke
../../djinn run -- uniscreen-render-smoke
```

Run `../../djinn run -- uniscreen-sdma-guest-smoke` in QEMU to check
both guest copy formats without a physical GPU. On a supported Radeon
development host, check both submission paths and launch the desktop
with guest GPU virtual addressing.

```sh
../../djinn run -- uniscreen-sdma-smoke
../../djinn run -- uniscreen-sdma-va-smoke
../../djinn run -- uniscreen-sdma-va-run
```

## Package the source

Use the [Execute Starter Kit](https://github.com/exec-software/exec/blob/b1544f1ca078d34c90cca51ac9e07c5f2b9795e1/docs/projects.md)
with `KIT` set to its absolute checkout path. Inspection, checking and
source packaging work in a standalone clone. The build and test recipes
use the commands above.

```sh
"$KIT/.execute/djinn.an" inspect --project "$PWD"
"$KIT/.execute/djinn.an" check --project "$PWD"
"$KIT/.execute/djinn.an" package --project "$PWD"
```

The initial commit preserves the exact [original source tree](https://github.com/exec-software/exec-anomalous/tree/bf6f6efb24af3ba1030d6426e3b54ba278bbeab0/vessels/anomalous-workspace-service).
Earlier changes remain in the [Anomalous history](https://github.com/exec-software/exec-anomalous/commits/bf6f6efb24af3ba1030d6426e3b54ba278bbeab0/vessels/anomalous-workspace-service).

The [outline subset and its license](src/uniscreen_outlines.md) accompany the desktop service.
