# [L] Clean, proven parsers replace the cros-codecs-derived ones

## Goal

kodecs-h264's bit reader (`BitReader`, `escape`, `unescape`), NAL unit, SPS
(with VUI and HRD), PPS, and slice-header parsing, and the `Parser` that
tracks a stream's parameter sets, run on new code written clean for proof.
Verus proves them panic-free and bounded in work and allocation by the
stream's level limits. A differential fuzz target against the
cros-codecs-derived parsers runs clean over the spike's corpus, the crate's
fuzz corpus, and `tests/data`. Every difference is fixed or recorded as a spec
violation the old parser accepted.

## Plan

- Start from the spike's parsers in `kodecs-h264-spike/` (its README lists
  the differences fuzzing found, and the
  [decoder epic's](/quest/m1/kodecs-h264/decoder/README.md) Plan its verdict),
  and cover every field moq-dev/moq reads today: moq-mux (catalog, VUI,
  parameter-set ids, SEI recovery points, MPEG-TS timing), moq-video (color,
  output order), and moq-vaapi (its decoder's SPS, PPS, and slice headers).
- Keep the public names those callers use where the new shape allows. Record
  any break in `MIGRATE.md`, to be shipped with
  [relicense](/quest/m1/kodecs-h264/relicense.md)'s release.
- The derived parser and writer stay in normal builds: `write.rs` and the
  public builders (`SpsBuilder`, `PpsBuilder`, `SliceHeaderBuilder`) depend on
  the derived parser's types, and moq-vaapi's encoder uses them. Land the new
  parsers beside them (as a new module, with the differential target), and
  leave switching the public API to
  [relicense](/quest/m1/kodecs-h264/relicense.md), which replaces parsers,
  builders, and writer at once.
- The derived code remains until relicense deletes it, so the crate stays
  BSD-3-Clause until then.
- The spike's fuzz corpus wasn't committed: grow it by running the spike's
  differential target (its README has the command) before moving the parsers
  out. Delete the spike's parser modules and its differential target once
  they have moved, and have `just verify` verify kodecs-h264 as well as the
  spike, whose `mc` module and its proofs stay for
  [baseline](/quest/m1/kodecs-h264/decoder/baseline.md).

## Waiting

- Maintainer: How should kodecs-h264, a published crate, carry the Verus proofs
  of its parsers? The spike wrote them in `verus! {}` blocks, which makes
  `vstd` (pinned to an exact prerelease matching the Verus release) a
  dependency of every build, including moq-dev/moq's.
  - Plain Rust with erased proof attributes, as kio does (Recommended) - plain and downstream builds compile no Verus crate, rustfmt and clippy see ordinary Rust, and a separate verify crate compiles the same sources with `vstd`; specs are more verbose to write
  - `verus! {}` blocks with `vstd` as a dependency, as the spike did - the least proof boilerplate, but every user compiles `vstd` and a Verus upgrade is a dependency bump in the published crate

