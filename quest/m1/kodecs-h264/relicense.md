# [M] kodecs-h264 drops the cros-codecs-derived code and is MIT OR Apache-2.0

## Goal

A clean writer replaces `write.rs`: `SpsBuilder`, `PpsBuilder`,
`SliceHeaderBuilder`, and `write`, which moq-vaapi's encoder uses and the
encoder's [intra](/quest/m2/kodecs-h264/intra.md) quest builds on. It
round-trips through the new parsers under fuzzing. The public API then switches
at once, from the derived parsers, builders, and writer to the new ones, and
the code descended from cros-codecs is deleted, with its oracle module and differential target:
`parser.rs`, `write.rs`, `bits.rs`, and whatever else the history traces to
moq-vaapi's cros copy. kodecs-h264 is MIT OR Apache-2.0 (the workspace license,
`LICENSE-MIT`/`LICENSE-APACHE`), and its `authors`, README, crate docs, and
`LICENSE` file no longer name cros-codecs. It publishes as its next
breaking version (0.2.0 unless another breaking release ships first), with a CHANGELOG and `MIGRATE.md`
entry. moq-dev/moq's users (moq-mux,
moq-video's NVENC, VA-API, and OpenH264 paths, moq-vaapi) build and pass their
tests against it before the bump PR there lands.

## Plan

- Write the writer from the spec, mirroring the new reader so each syntax
  element is defined once, and check it against the derived writer's output
  over the fuzz corpus before deleting that.
- Confirm nothing derived remains: `git log --follow` on each file back to its
  move from moq-dev/moq, and a search for the cros-codecs names and comments.
- Leave out of the new API what nothing reads (found by the
  code audit ([moq-dev/kodecs#23](https://github.com/moq-dev/kodecs/pull/23)), 2026-11-30, against moq-dev/moq's
  `quest/m2/kodecs/k264` branch), and list each in `MIGRATE.md`:
  `SliceHeader::field`, `impl From<u8> for NaluType` (duplicates
  `NaluType::new`), `RefPicListModification::abs_diff_view_idx_minus1` (never
  parsed or written), `NaluHeader::len` (always 1),
  `SpsBuilder::{mb_adaptive_frame_field_flag, delta_pic_order_always_zero_flag,
  seq_scaling_matrix_present_flag}` (the last sets the flag over all-zero lists,
  which the writer marks absent, so a decoder uses Table 7-2's defaults instead),
  `PpsBuilder::num_ref_idx_l1_default_active`, and
  `SliceHeaderBuilder`'s five `num_ref_idx_*` setters. Define once what the
  derived code duplicates: the high-profile `profile_idc` list, SPS and PPS
  scaling-list parsing and writing, Table 7-2's default-list choice, emulation
  prevention (`NalWriter::push` and `escape`), and the L0/L1 copies in
  `ref_pic_list_modification` and `pred_weight_table`.
- Migrate workspace dependent `kodecs-h265` (`kodecs-h265/src/bits.rs`,
  `Error` mappings, and `kodecs-h265/Cargo.toml`'s `kodecs-h264` version
  requirement) to the new `kodecs-h264` reader/error API in the same breaking
  switch so the workspace continues to build and pass tests.
- Check moq-dev/moq with a local `[patch.crates-io]` that never lands
  (kodecs's cross-repository rule). Then bump the version there in its own PR,
  with `cargo clippy` and `cargo nextest` on moq-mux, moq-video (with
  `nvidia`), and moq-vaapi on Linux.

## Required

- [Parsers](/quest/m1/kodecs-h264/parsers.md) - the clean parsers the writer round-trips through and the public API switches to
