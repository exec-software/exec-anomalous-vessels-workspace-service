# ADR 0011 — Report presented scene usage

Accepted 2027-01-01.

## Context

The desktop can show how much of its bounded display list a scene uses.
Ny submits drawing operations while the Rust bridge owns the recorded
primitives and layer boundaries. A queued scene can be refused and
replayed on the CPU. Counting submissions could report an incomplete
frame or count that replay twice.

## Decision

Capture two words in the existing Rust bridge at `complete_frame`,
after the last acknowledgement and before clearing the list. This is
the shared completion point for queued scenes and CPU rows. The raster
module supplies the counts and capacities. Ny chooses how to label and
display the readings.

| Display word | Low 16 bits | Bits 16–31 |
| --- | --- | --- |
| 42 | Recorded primitives | Primitive capacity |
| 43 | Explicit layer groups | Layer capacity |

All higher bits are zero. Each explicit group reserves a slot even if
empty or transparent. The implicit base and blur boundary consume none.
Both words start at zero on launch. A zero capacity means unavailable.
A valid empty count retains its capacity. An inconsistent list returns
two zero words.

## Consequences

The next paint observes the previous completed frame, including any
commands the measuring card contributed. A partial submission leaves
the previous pair intact. A refused queue updates the pair only when
CPU replay succeeds. These counts measure display list occupancy and
provide no estimate of system CPU, memory or GPU use.

The pair stays in the current workspace session. Reads require no new
rite, permission, frame request or profile write. The existing scene
encoding and launch records remain unchanged.

## Verification

Run the [standalone raster tests](../../readme.md#compare-a-hosted-renderer).
They cover empty and full lists, invalid counts, empty groups, a blur
boundary and the independence of a captured pair from later recording.
In an assembled desktop, read both words before the first frame and on
the next paint. Check that the same scene reports the same counts on
CPU rows, a successful queue and a refused queue followed by CPU replay.
Relaunch and check for two zero words before the first presentation.
