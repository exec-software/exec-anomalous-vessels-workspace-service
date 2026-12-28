# ADR 0002 — Stream Uniscreen scenes to a negotiated QEMU renderer

Accepted 2026-12-28.

## Context

The desktop already records a display list for each frame. Compositing all
768 rows in the guest before requesting hosted rendering would duplicate the
work and lose the original primitives. A host can also decline a frame after
the guest has started sending it.

## Decision

Keep the row path as the default. The optional `uniscreen_queue` feature
reads the high half of entry word 4. Values 3 and 4 select QEMU with a Radeon
or Mesa reference renderer respectively. All other values select CPU rows.
Ny reads the current selection at display word 12. The guest sends nonempty
lists through the existing `display_update` rite with `display_patch` payload
and `display_update` rights. Only the private payload body changes.

The 40-byte little-endian header starts with the size and version as two
16-bit values (40 and 2). Six 32-bit fields follow in order.

| Field | Meaning |
| --- | --- |
| Magic | `0x31515256` (`VRQ1`) |
| Primitive count | 1 to 1,792 |
| Explicit layer count | 0 to 24 |
| Blur | First foreground layer, numbered from 1, or 0 for no active boundary |
| Offset | Zero-based record index in the combined list |
| Count | Smaller of 334 and the number of records remaining |

The final 12 header bytes are zero. Send all explicit layers in order,
then all primitives. Each record is 12 bytes. A layer stores five unsigned
16-bit values (first primitive index, left, top, right and bottom), a byte
of opacity and one zero byte. Keep empty groups and represent negative spans
as empty clips. A primitive stores four signed 16-bit fields (`x`, `y`, `end`
and `bottom`), the red, green and blue bytes and its tag. The fields retain
the raster module's packing, including gradient opacity. The opaque base is
implicit. No pointer, hardware address or shader crosses this interface.

The Linux host checks framing and passes its own contiguous copy of the
records to `composition::decode_scene`. This reconstructs layers and primitives
through the raster constructors and checks the canonical bytes. The host
owns device selection and any further renderer limits.

## Consequences

The guest needs one 4,048-byte scratch buffer and at most six calls per
scene. It skips CPU rasterization after the last successful acknowledgement.
An empty list uses CPU rows. A well-formed empty `denied` reply permanently
retires the provider for this session and replays the same list as version
1 rows starting at row zero. The receiver must discard any partial scene on
denial. Other errors or malformed replies withdraw the service. Pin the host
and guest together when changing this private encoding.

## Verification

Run the [standalone tests](../../readme.md#compare-a-hosted-renderer) on Linux.
They cover byte order, chunk boundaries, clipped corners, empty groups,
malformed records and a denial partway through a frame. Build the freestanding
service with the same Ny object and runtime before and after the change.
Compare the default `uniscreen` binaries and build with `uniscreen_queue`
to check the linker limits. With the matching QEMU handler, compare guest
frames for both an accepted scene and a denied scene replayed as rows.
