# [L] Port the libopus 1.6.1 CELT decoder to safe Rust

## Goal

`kodecs-opus`'s new `#![forbid(unsafe_code)]` module tree includes a complete,
idiomatic safe-Rust port of libopus 1.6.1's float CELT decoder and CELT packet
loss concealment. Driven through a minimal single-stream CELT-only dispatch
shim in `kodecs-opus`'s temporary `#[doc(hidden)]` staging module, it matches
C libopus 1.6.1's public `opus_multistream_decode_float` (family 0 mono and
stereo, gain 0) bit for bit in `kodecs-opus-harness` on all single-stream
CELT-only streams (clean and single/burst/long loss patterns) and all
single-stream CELT frames in the RFC 8251 test vectors.

## Plan

- Port libopus 1.6.1's non-ML float CELT decode path (`celt/celt_decoder.c`,
  `celt/celt.c`, `celt/bands.c`, `celt/cwrs.c`, `celt/kiss_fft.c`,
  `celt/laplace.c`, `celt/mathops.c`, `celt/mdct.c`, `celt/modes.c`,
  `celt/pitch.c`, `celt/quant_bands.c`, `celt/rate.c`, `celt/vq.c`,
  `celt/celt_lpc.c`, and the static 48 kHz mode tables). Skip ML/DNN paths
  (no OSCE, LACE/NoLACE, DRED, Deep PLC, or BWE).
- Use owned Rust structs (`CeltDecoder` with typed buffers instead of trailing
  variable-length C allocations), slice indexing, and fixed stack scratch
  buffers so decoding does no per-frame heap allocation.
- Preserve scalar C 1.6.1 floating-point evaluation order so output is
  bit-exact against scalar C 1.6.1 (`-ffp-contract=off`, no SIMD).
- Expose a minimal single-stream CELT-only decoder shim (packet parse from
  [decoder-core](/quest/m1/opus-safe/decoder-core.md) plus `CeltDecoder` and
  CELT PLC) in the temporary `#[doc(hidden)]` staging module so
  `kodecs-opus-harness` compares it directly against C 1.6.1's public
  `opus_multistream_decode_float` (family 0, gain 0) on single-stream
  CELT-only streams and CELT RFC 8251 vectors. Gain, DTX, hybrid transitions,
  5.1 multistream, and full reset stay in
  [decoder](/quest/m1/opus-safe/decoder.md).

Public API: extends the temporary `#[doc(hidden)]` unstable staging module
for `kodecs-opus-harness` (removed in
[decoder](/quest/m1/opus-safe/decoder.md)). Wire: none.

## Required

- [Port libopus 1.6.1 range coder, packet parser, and shared core](/quest/m1/opus-safe/decoder-core.md) - shared range decoder, packet parser, and module layout
