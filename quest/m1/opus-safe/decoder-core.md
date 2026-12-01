# [S] Port libopus 1.6.1 range coder, packet parser, and shared core

## Goal

`kodecs-opus` has a private `#![forbid(unsafe_code)]` module tree beside the
c2rust modules containing clean, idiomatic safe-Rust ports of libopus 1.6.1's
range decoder and range encoder, Opus packet/TOC parser, and shared constants
and error/mode types. Packet and TOC parsing match C libopus 1.6.1's public
`opus_packet_*` API bit for bit in `kodecs-opus-harness`, and the range coder
matches the existing c2rust range coder bit for bit in unit tests (its RFC
6716 algorithm is unchanged from 1.3.1 to 1.6.1). PR #19's losing candidate
artifacts (`kodecs-opus/src/spike/`, `opus-pure` dependency and adapter in
`kodecs-opus-harness`) are removed, and
[CANDIDATES.md](/kodecs-opus-harness/CANDIDATES.md) is marked historical with
the chosen path (c) rollout.

## Plan

- Per the 2026-12-01 [epic decision](/quest/m1/opus-safe/README.md), this
  quest sets up the shared foundation so
  [decoder-celt](/quest/m1/opus-safe/decoder-celt.md) and
  [decoder-silk](/quest/m1/opus-safe/decoder-silk.md) (and later
  [encoder-celt](/quest/m1/opus-safe/encoder-celt.md) and
  [encoder-silk](/quest/m1/opus-safe/encoder-silk.md)) can proceed in
  parallel.
- Port from libopus 1.6.1 C sources (available in the dev shell tarball):
  - Range coder (`celt/entcode.{h,c}`, `celt/entdec.{h,c}`, `celt/entenc.{h,c}`):
    read-only `&[u8]` buffer for the decoder and `&mut [u8]` buffer for the
    encoder, with no raw pointers or `&mut` aliasing over caller input.
  - Packet and TOC parsing (`src/opus.c` `opus_packet_parse_impl`, frame count,
    samples per frame, bandwidth, mode, channels, padding).
  - Shared error/config/bandwidth/mode enums and float/rounding helpers
    matching scalar C 1.6.1 (`float2int` round-to-nearest-even, no FMA).
- Verification:
  - Bind C libopus 1.6.1's public `opus_packet_parse` and
    `opus_packet_get_samples_per_frame` symbols in
    `kodecs-opus-harness/src/libopus.rs`, and check the new packet/TOC parser
    against them across valid, padded, multi-frame, and malformed packets via a
    temporary `#[doc(hidden)]` unstable module in `kodecs-opus`.
  - Verify the range decoder and range encoder inside `kodecs-opus` unit tests
    with encode/decode round trips and bit-exact comparison against the
    vendored c2rust range coder (`celt/entdec.rs`, `celt/entenc.rs`).
- Clean up after PR #19: delete `kodecs-opus/src/spike/`, drop the `opus-pure`
  dependency and `kodecs-opus-harness/src/pure.rs` adapter, and add a short
  header to `kodecs-opus-harness/CANDIDATES.md` marking it historical,
  recording the 2026-12-01 choice of path (c) on libopus 1.6.1, and linking to
  `/quest/m1/opus-safe/README.md`.
- Leave `kodecs-opus`'s public `Decoder`, `Encoder`, and `packet` API wired to
  the existing c2rust implementation until
  [decoder](/quest/m1/opus-safe/decoder.md) swaps decoding over.

Public API: adds a temporary `#[doc(hidden)]` unstable staging module for
`kodecs-opus-harness` (not part of the semver contract; deleted once
[encoder](/quest/m1/opus-safe/encoder.md) lands). Wire: none.
