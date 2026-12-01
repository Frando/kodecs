# [L] Port the libopus 1.6.1 CELT decoder to safe Rust

## Goal

`kodecs-opus`'s new `#![forbid(unsafe_code)]` module tree includes a complete,
idiomatic safe-Rust port of libopus 1.6.1's float CELT decoder and CELT packet
loss concealment, verified bit-exact against scalar C libopus 1.6.1 in
`kodecs-opus-harness` on all CELT-only streams (clean, single/burst/long
losses, reset, gain) and all CELT RFC 8251 test vectors.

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
- Expose a harness-accessible test entry point so `kodecs-opus-harness` tests
  the new CELT decoder directly against C 1.6.1 before the full
  [decoder swap](/quest/m1/opus-safe/decoder.md).

Public API: none. Wire: none.

## Required

- [Port libopus 1.6.1 range coder, packet parser, and shared core](/quest/m1/opus-safe/decoder-core.md) - shared range decoder, packet parser, and module layout
