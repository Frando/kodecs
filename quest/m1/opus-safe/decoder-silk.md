# [L] Port the libopus 1.6.1 SILK decoder to safe Rust

## Goal

`kodecs-opus`'s new `#![forbid(unsafe_code)]` module tree includes a complete,
idiomatic safe-Rust port of libopus 1.6.1's SILK decoder, resampler, packet
loss concealment, and comfort noise generator. Driven through a minimal
single-stream SILK-only dispatch shim in `kodecs-opus`'s temporary
`#[doc(hidden)]` staging module, it matches C libopus 1.6.1's public
`opus_multistream_decode_float` (family 0 mono and stereo, gain 0) bit for bit
in `kodecs-opus-harness` on all single-stream non-DTX SILK-only streams (clean
and single/burst/long loss patterns) and all single-stream SILK frames in the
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
- Expose a minimal single-stream SILK-only decoder shim (packet parse from
  [decoder-core](/quest/m1/opus-safe/decoder-core.md), `SilkDecoder`,
  int16-to-float scaling, and soft-clipping) in the temporary `#[doc(hidden)]`
  staging module so `kodecs-opus-harness` compares it directly against C
  1.6.1's public `opus_multistream_decode_float` (family 0, gain 0) on
  single-stream non-DTX SILK streams and SILK RFC 8251 vectors. Top-level DTX
  (1-byte packet to PLC dispatch), gain, hybrid transitions, 5.1 multistream,
  and full reset stay in [decoder](/quest/m1/opus-safe/decoder.md).

Public API: extends the temporary `#[doc(hidden)]` unstable staging module
for `kodecs-opus-harness` (removed in
[decoder](/quest/m1/opus-safe/decoder.md)). Wire: none.

## Required

- [Port libopus 1.6.1 range coder, packet parser, and shared core](/quest/m1/opus-safe/decoder-core.md) - shared range decoder, packet parser, and module layout
