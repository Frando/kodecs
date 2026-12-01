# The decoder

## Goal

kodecs-h264 decodes progressive 8-bit 4:2:0 H.264 up to High profile and passes the
conformance streams in scope, with the [root goal's](/quest/m1/kodecs-h264/README.md) safety
proofs holding throughout. Its own work, once every child lands: settle the
public API, a `Decoder` that takes NAL units (or parts of them) and returns
frames or a typed error. Then present the maintainer with whether moq-video
should replace OpenH264's decoder with it, with benchmark numbers.

## Plan

The [spike](/quest/m1/kodecs-h264/spike.md) records its verdict here: whether to
continue, and what to change about how the children are proved.

Safety model (decided 2026-11-28): memory safety comes from safe Rust, plus
Verus proofs that every call into an `unsafe` kernel wrapper meets its
contract. The parsers and reference picture management are proven to bound
work and allocation by level limits. Panic-freedom on hostile input elsewhere
is tested by fuzzing, not proven.

Architecture, recommended for the first child so later ones don't refactor it:

- Lay out per-macroblock state as structure-of-arrays in a ring of the current
  and previous macroblock rows, with neighbors at fixed offsets, as edge264
  does, instead of OpenH264's per-macroblock structs and copies into scratch
  buffers.
- Reconstruct straight into the output picture, with padded borders so motion
  compensation needs edge emulation only for blocks that cross them.
- Deblock each macroblock row one row behind reconstruction, while its pixels
  are still in cache.
- Keep the decode loop resumable at macroblock boundaries, so the
  [latency child](/quest/m1/kodecs-h264/decoder/latency.md) can feed it partial slices.
- One frame on one core is the unit; no frame threading (it adds a frame of
  latency per thread).
