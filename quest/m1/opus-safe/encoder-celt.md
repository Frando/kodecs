# [L] Port the libopus 1.6.1 CELT encoder to safe Rust

## Goal

`kodecs-opus`'s `#![forbid(unsafe_code)]` libopus 1.6.1 module tree includes a
complete, idiomatic safe-Rust port of libopus 1.6.1's float CELT encoder.
Driven through a minimal CELT-only encoder shim in `kodecs-opus`'s temporary
`#[doc(hidden)]` staging module, it matches C libopus 1.6.1's public
`opus_encode_float` (forced to `MODE_CELT_ONLY` via `OPUS_SET_FORCE_MODE`)
packet for packet in `kodecs-opus-harness` on all CELT-only encoder streams.

## Plan

- Port libopus 1.6.1's non-ML float CELT encode path (`celt/celt_encoder.c`
  and the encode paths of `celt/bands.c`, `celt/cwrs.c`, `celt/laplace.c`,
  `celt/mdct.c`, `celt/pitch.c`, `celt/quant_bands.c`, `celt/rate.c`,
  `celt/vq.c`, `celt/celt_lpc.c`), reusing the range encoder, tables, FFT/MDCT,
  and shared helpers already in the safe 1.6.1 module tree.
- Use owned structs and stack scratch buffers (no per-frame heap allocations)
  and preserve scalar C 1.6.1 float evaluation order and `lrintf`
  round-to-nearest-even semantics so encoded packets match C 1.6.1 byte for
  byte.
- Add `OPUS_SET_FORCE_MODE` support to `kodecs-opus-harness/src/libopus.rs`
  (using the public `opus_encoder_ctl` symbol) and expose a minimal CELT-only
  encoder shim in `kodecs-opus`'s temporary `#[doc(hidden)]` staging module
  so `kodecs-opus-harness` verifies encoded packets byte for byte against C
  1.6.1 before [encoder](/quest/m1/opus-safe/encoder.md) swaps the public
  `Encoder`.

Public API: adds a temporary `#[doc(hidden)]` unstable staging hook for
`kodecs-opus-harness` (removed in
[encoder](/quest/m1/opus-safe/encoder.md)). Wire: none.

## Required

- [Switch kodecs-opus decoding to the safe libopus 1.6.1 port](/quest/m1/opus-safe/decoder.md) - establishes the safe 1.6.1 decoder, shared CELT primitives, and C 1.6.1 harness baseline
