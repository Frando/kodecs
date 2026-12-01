# [L] Clean, proven parsers replace the cros-codecs-derived ones

## Goal

kodecs-h264's bit reader (`BitReader`, `escape`, `unescape`), NAL unit, SPS
(with VUI and HRD), PPS, and slice-header parsing, and the `Parser` that
tracks a stream's parameter sets, run on new code written clean for proof.
Verus proves them panic-free and bounded in work and allocation by the
stream's level limits. A differential fuzz target against the
cros-codecs-derived parsers runs clean over the spike's corpus, the crate's
fuzz corpus, and `tests/data`. Every difference is fixed or recorded as a spec
violation the old parser accepted. The derived parsers then serve only that
target, behind `#[cfg(any(test, fuzzing))]`.

## Plan

- Start from what survives the [spike](/quest/m1/kodecs-h264/spike.md), and
  cover every field moq-dev/moq reads today: moq-mux (catalog, VUI,
  parameter-set ids, SEI recovery points, MPEG-TS timing), moq-video (color,
  output order), and moq-vaapi (its decoder's SPS, PPS, and slice headers).
- Keep the public names those callers use where the new shape allows. Record
  any break in `MIGRATE.md`, to be shipped with
  [relicense](/quest/m1/kodecs-h264/relicense.md)'s release.
- The derived code remains until relicense deletes it, so the crate stays
  BSD-3-Clause until then.

## Required

- [Spike](/quest/m1/kodecs-h264/spike.md) - the proof approach and first parsers this finishes
