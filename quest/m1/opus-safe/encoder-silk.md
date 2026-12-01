# [L] Port the libopus 1.6.1 SILK encoder to safe Rust

## Goal

`kodecs-opus`'s `#![forbid(unsafe_code)]` libopus 1.6.1 module tree includes a
complete, idiomatic safe-Rust port of libopus 1.6.1's float SILK encoder
(including VAD, DTX, stereo, resampler, LPC/LTP analysis, and noise shaping).
Driven through a minimal SILK-only encoder shim in `kodecs-opus`'s temporary
`#[doc(hidden)]` staging module, it matches C libopus 1.6.1's public
`opus_encode_float` (forced to `MODE_SILK_ONLY` via `OPUS_SET_FORCE_MODE`)
packet for packet in `kodecs-opus-harness` on all SILK-only encoder streams.

## Plan

- Port libopus 1.6.1's non-ML float SILK encode path (`silk/enc_API.c`,
  `silk/init_encoder.c`, `silk/control_codec.c`, `silk/control_SNR.c`,
  `silk/control_audio_bandwidth.c`, `silk/check_control_input.c`,
  `silk/VAD.c`, `silk/HP_variable_cutoff.c`, `silk/LP_variable_cutoff.c`,
  `silk/NSQ.c`, `silk/NSQ_del_dec.c`, `silk/NLSF_encode.c`,
  `silk/NLSF_del_dec_quant.c`, `silk/NLSF_VQ*.c`, `silk/A2NLSF.c`,
  `silk/process_NLSFs.c`, `silk/quant_LTP_gains.c`, `silk/VQ_WMat_EC.c`,
  `silk/encode_indices.c`, `silk/encode_pulses.c`, `silk/stereo_encode_pred.c`,
  `silk/stereo_find_predictor.c`, `silk/stereo_quant_pred.c`,
  `silk/stereo_LR_to_MS.c`, and `silk/float/*`), reusing the range encoder,
  resampler, and shared SILK primitives from
  [decoder-silk](/quest/m1/opus-safe/decoder-silk.md). Skip ML/DNN paths (no
  DRED or neural features).
- Use owned structs and stack scratch buffers, preserving scalar C 1.6.1
  arithmetic and rounding so encoded packets and DTX state match C 1.6.1 byte
  for byte.
- Use `OPUS_SET_FORCE_MODE` in `kodecs-opus-harness/src/libopus.rs` (public
  `opus_encoder_ctl`) and expose a minimal SILK-only encoder shim in
  `kodecs-opus`'s temporary `#[doc(hidden)]` staging module so
  `kodecs-opus-harness` verifies encoded packets and DTX behavior byte for
  byte against C 1.6.1 before [encoder](/quest/m1/opus-safe/encoder.md) swaps
  the public `Encoder`.

Public API: adds a temporary `#[doc(hidden)]` unstable staging hook for
`kodecs-opus-harness` (removed in
[encoder](/quest/m1/opus-safe/encoder.md)). Wire: none.

## Required

- [Switch kodecs-opus decoding to the safe libopus 1.6.1 port](/quest/m1/opus-safe/decoder.md) - establishes the safe 1.6.1 decoder, shared SILK primitives, and C 1.6.1 harness baseline
