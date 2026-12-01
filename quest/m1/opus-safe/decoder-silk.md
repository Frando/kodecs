# [L] Port the libopus 1.6.1 SILK decoder to safe Rust

## Goal

`kodecs-opus`'s new `#![forbid(unsafe_code)]` module tree includes a complete,
idiomatic safe-Rust port of libopus 1.6.1's SILK decoder, resampler, packet
loss concealment, and comfort noise generator, verified bit-exact against
scalar C libopus 1.6.1 in `kodecs-opus-harness` on all SILK-only streams
(mono, stereo, DTX, clean, single/burst/long losses, reset, gain) and all SILK
RFC 8251 test vectors.

## Plan

- Port libopus 1.6.1's non-ML SILK decode path (`silk/dec_API.c`,
  `silk/init_decoder.c`, `silk/decoder_set_fs.c`, `silk/decode_frame.c`,
  `silk/decode_core.c`, `silk/decode_indices.c`, `silk/decode_parameters.c`,
  `silk/decode_pitch.c`, `silk/decode_pulses.c`, `silk/PLC.c`, `silk/CNG.c`,
  `silk/NLSF*.c`, `silk/LPC*.c`, `silk/stereo_*.c`, `silk/shell_coder.c`,
  `silk/code_signs.c`, `silk/gain_quant.c`, `silk/biquad_alt.c`,
  `silk/bwexpander*.c`, `silk/resampler*.c`, and the SILK decode tables).
  Skip ML/DNN paths (no DRED, Deep PLC, OSCE, or BWE).
- Use owned Rust structs (no zeroed `&'static` table references or raw pointer
  aliasing) and fixed stack scratch arrays instead of per-frame `Vec`
  allocations (recovering the SILK decode overhead PR #19 observed in the
  c2rust code).
- Preserve exact fixed-point integer arithmetic and scalar C 1.6.1 rounding
  (including signed 16-bit saturation in `PLC` and `CNG`) so output is
  bit-exact against scalar C 1.6.1.
- Expose a harness-accessible test entry point so `kodecs-opus-harness` tests
  the new SILK decoder directly against C 1.6.1 before the full
  [decoder swap](/quest/m1/opus-safe/decoder.md).

Public API: none. Wire: none.

## Required

- [Port libopus 1.6.1 range coder, packet parser, and shared core](/quest/m1/opus-safe/decoder-core.md) - shared range decoder, packet parser, and module layout
