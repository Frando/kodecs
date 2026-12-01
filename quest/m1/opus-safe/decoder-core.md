# [S] Port libopus 1.6.1 range coder, packet parser, and shared core

## Goal

`kodecs-opus` has a private `#![forbid(unsafe_code)]` module tree beside the
c2rust modules containing clean, idiomatic safe-Rust ports of libopus 1.6.1's
range decoder and range encoder, Opus packet/TOC parser, and shared constants
and error/mode types, unit-tested bit-exact against C libopus 1.6.1. PR #19's
losing candidate artifacts (`kodecs-opus/src/spike/`, `opus-pure` dependency
and adapter in `kodecs-opus-harness`) are removed while keeping the C 1.3.1
and C 1.6.1 harness, RFC 8251 vectors, streams, fuzz target, and benches.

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
- Clean up after PR #19: delete `kodecs-opus/src/spike/`, drop the `opus-pure`
  dependency and `kodecs-opus-harness/src/pure.rs` adapter (keep
  `CANDIDATES.md` as historical record or note the cleanup in its header).
- Verify range coder round-trips and packet parsing against C 1.6.1 across
  valid, padded, multi-frame, and malformed packets, and leave `kodecs-opus`'s
  public API still wired to the existing c2rust implementation until
  [decoder](/quest/m1/opus-safe/decoder.md) swaps it over.

Public API: none. Wire: none.
