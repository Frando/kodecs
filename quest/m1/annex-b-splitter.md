# [S] Share one Annex B splitter between kodecs-h264 and kodecs-h265

## Goal

`kodecs-h264` exposes one clean Annex B start-code unit splitter (skipping units
whose header fails to parse so `Err` means end of stream) and `kodecs-h265`
builds its `Nalu` framing on top of it instead of duplicating start-code search
and trailing-zero trimming. NAL header parsing stays per-codec.

## Plan

Decided 2026-12-02 (maintainer, /quest-import): ✅ expose the shared Annex B
splitter from `kodecs-h264` after `relicense.md` lands (rejected: creating a
new shared workspace crate; sharing the deprecated BSD-3-Clause `nal.rs` before
`relicense.md`).

- Context: `kodecs-h265` ([moq-dev/kodecs#63](https://github.com/moq-dev/kodecs/pull/63))
  already depends on `kodecs-h264` (for `BitReader`) and copies `nal.rs`'s
  Annex B start-code search, trailing-zero trim, `into_owned`, and `AsRef`.
  Waiting until `relicense.md` lands ensures both crates share the clean
  MIT OR Apache-2.0 splitter rather than the cros-codecs-derived `nal.rs`.
- Expose a unit-splitting helper from `kodecs-h264` (for example returning raw
  NAL unit byte slices without start codes or trailing zeros) and layer both
  crates' `Nalu::next` and `Nalu::new` on top of it.
- Keep `kodecs-h265`'s "skip invalid units so an error means end of stream"
  contract in both crates: skip empty/zero-length units (which `kodecs-h264`'s
  legacy `Nalu::next` returned `Err(Eof)` for mid-stream) and units whose
  header fails to parse (such as a set `forbidden_zero_bit`). Add tests
  covering empty units between start codes (e.g. `00 00 01 00 00 00 01 67 ...`),
  malformed headers, trailing start codes, and trailing zero bytes, and record
  the `Nalu::next` behavior change in `kodecs-h264`'s `CHANGELOG.md` and
  `MIGRATE.md`.

## Required

- [Relicense](/quest/m1/kodecs-h264/relicense.md) - switches `kodecs-h264` to its clean MIT OR Apache-2.0 NAL framing

## Closes

- [#67](https://github.com/moq-dev/kodecs/issues/67)
