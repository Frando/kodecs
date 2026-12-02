# [S] Bound retained PPS bytes and evict failed parameter sets in syntax::Parser

## Goal

In `kodecs-h264`'s new `syntax::Parser`, each stored PPS retains only the bytes
holding the syntax it actually read (not trailing RBSP padding), and when a
replacement SPS or PPS fails to parse, the earlier parameter set under that id
is evicted (while a previously stored PPS survives its SPS going missing so it
can re-parse once the SPS returns), matching `kodecs-h265`. Does not patch the
legacy `parser.rs` that `relicense.md` deletes.

## Plan

Decided 2026-12-02 (maintainer, /quest-import): ✅ fix PPS retention and failed
parameter-set eviction in `kodecs-h264`'s new `syntax::Parser` rather than
patching the deprecated `parser.rs` (rejected: patching legacy `parser.rs`
before `relicense.md` deletes it).

- Context: `kodecs-h265` closed both gaps in
  [moq-dev/kodecs#63](https://github.com/moq-dev/kodecs/pull/63), and
  inspection of [moq-dev/kodecs#62](https://github.com/moq-dev/kodecs/pull/62)
  (`kodecs-h264/src/syntax/parser.rs`) showed that `syntax::Parser` still
  retains the full unescaped `rbsp` `Vec<u8>` per PPS and returns early on SPS
  or PPS parse failure without clearing the existing slot.
- Trim the retained PPS RBSP slice to only the bytes consumed by `Pps::parse`
  (while keeping Verus proofs green). On re-parse when its SPS updates, skip
  the trailing-bits (`finish()`) check as `kodecs-h265` does, so a PPS whose
  `more_rbsp_data()` optional tail ends on a byte boundary does not lose its
  stop-bit byte and fail re-parsing.
- On SPS (`unit_type == 7`) parse failure, skip the 24-bit prefix
  (`profile_idc`, constraint flags, and `level_idc`) to read
  `seq_parameter_set_id` (via a `peek_id` helper like `kodecs-h265`'s
  `Sps::peek_id`) and clear `self.sps[id]`. On PPS (`unit_type == 8`) parse
  failure, read the leading `ue(v)` `pic_parameter_set_id` and clear
  `self.pps[id]`. Verify NAL type before evicting anything. A previously stored
  PPS survives its SPS going missing so it re-parses when the SPS returns,
  while a new PPS whose SPS is missing fails and clears its id (matching
  `kodecs-h265`, so no unparsed PPS with unknown syntax length is stored).
- Add tests matching `kodecs-h265`'s `a_pps_keeps_only_its_syntax` (including a
  PPS with the `more_rbsp_data()` optional tail),
  `a_failed_parameter_set_replaces_its_id`, and
  `a_unit_of_another_type_replaces_nothing`.

## Required

- [Parsers](/quest/m1/kodecs-h264/parsers.md) - lands `kodecs-h264::syntax::Parser`

## Closes

- [#66](https://github.com/moq-dev/kodecs/issues/66)

## Related

- [Relicense](/quest/m1/kodecs-h264/relicense.md) - switches `kodecs-h264`'s public API to `syntax::Parser` and deletes legacy `parser.rs`
