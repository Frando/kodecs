# [L] Close the gap to ffmpeg's decoder

## Goal

Profile k264 against ffmpeg's `h264` on the harness's benchmark clips, and
shrink the gap: new assembly kernels where OpenH264's are missing or slow
(AVX2 and NEON first), less control-code overhead, and memory layout. Each
change keeps output bit-exact and every proof passing, and reports its
effect.

## Plan

- No fixed bar (maintainer, 2026-11-28): the gap to ffmpeg is the number to
  shrink, and OpenH264 is the comparison for what k264 replaces.
- ffmpeg's assembly is LGPL: work from the spec and profiles, not its source.
- Recommended: no frame threading. It adds a frame of latency per thread,
  which live playback can't afford. Measure single-core speed first, then
  decide about slice threading only if real streams carry multiple slices.

## Hosts

- linux - x86_64 kernels (AVX2)
- macos - arm64 kernels (NEON)

## Required

- [High](/quest/m1/decoder/high.md) - the full decoder this measures
- [Kernels](/quest/m1/decoder/kernels.md) - the scalar twins new kernels are checked against
