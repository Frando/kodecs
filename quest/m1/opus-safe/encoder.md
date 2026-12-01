# [M] Switch kodecs-opus encoding to the safe libopus 1.6.1 port and delete c2rust

## Goal

`kodecs-opus`'s `Encoder` (`Application`, `Signal`, bitrate, DTX, `in_dtx`,
lookahead, reset, `encode_float`) runs entirely on the safe libopus 1.6.1 port
and matches scalar C libopus 1.6.1 packet for packet across every harness
setting. All remaining c2rust code (`externs.rs`, `varargs.rs`, old transpiled
`celt/`, `silk/`, `src/`) is deleted, `kodecs-opus` uses workspace
`edition = "2024"` and compiles under `#![forbid(unsafe_code)]`, and
`kodecs-opus-harness` drops its C 1.3.1 build and compares both encode and
decode against C 1.6.1.

## Plan

- Port libopus 1.6.1's top-level Opus encoder (`src/opus_encoder.c`,
  `src/analysis.c`, `src/mlp.c`, `src/mlp_data.c`, `src/repacketizer.c` as
  needed for multi-frame packets and hybrid/mode selection). Note that
  `src/analysis.c`'s tiny 1990s-style tonality MLP (`mlp.c` / `mlp_data.c`,
  already present in libopus 1.3.1) is part of core mode selection, not the
  libopus 1.5/1.6 neural features (DRED/Deep PLC/OSCE/BWE) which stay out of
  scope.
- Wire `kodecs_opus::Encoder` to the safe 1.6.1 implementation with no public
  API changes, and delete all remaining c2rust files, `allow(warnings)`
  suppressions, and temporary harness test hooks.
- Update `kodecs-opus/Cargo.toml` (description, `edition.workspace = true`,
  drop any unused c2rust-only dependencies such as `arrayref` or `num-complex`
  if no longer needed) and `kodecs-opus/README.md` to reflect the clean safe
  Rust port of libopus 1.6.1.
- Update `kodecs-opus-harness` and `flake.nix` to remove the C libopus 1.3.1
  build and verify every decode, encode, and RFC 8251 vector test against C
  libopus 1.6.1; record swole encode and decode benchmarks against C 1.6.1 in
  the PR body.

Public API: none (same `Encoder`, `Application`, `Signal`, and `Error` API;
encoded packets advance from libopus 1.3.1 to libopus 1.6.1, which is
wire-compatible). Wire: none.

## Required

- [Port the libopus 1.6.1 CELT encoder to safe Rust](/quest/m1/opus-safe/encoder-celt.md) - safe CELT 1.6.1 encode path
- [Port the libopus 1.6.1 SILK encoder to safe Rust](/quest/m1/opus-safe/encoder-silk.md) - safe SILK 1.6.1 encode path
