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
- The spike refuses a NAL unit whose last byte is zero (7.4.1). Annex B
  framing strips those as trailing zeros, but length-prefixed (avcC) input
  keeps a muxer's padding, so trim trailing zeros at the API boundary the
  same way.
- Decided 2026-12-01 (maintainer, /quest-run): ✅ plain Rust with erased
  proof attributes, as kio does, so downstream builds compile no Verus crate
  (rejected: `verus! {}` blocks with `vstd` as a dependency).

## Waiting

- Maintainer: How should the clean SPS API preserve metadata for streams the decoder cannot accept? moq-mux's interlaced fixture needs catalog and timing fields, and its catalog reader can use the SPS prefix when VUI parsing fails.
  - Expose a metadata reader and keep strict SPS admission in the stream parser (Recommended) - A transmuxer can read interlaced metadata or a valid prefix without putting a partially validated SPS in decoder state.
  - Use one general SPS representation with explicit VUI status and a checked conversion into decoder state - Both callers share one type, and both must handle partial metadata.
- Maintainer: What bounds work on the raw NAL before its SPS is known? Annex B framing and avcC padding removal can scan arbitrarily many transport bytes. The spike's unescape also reserves space from the input length. Frame and DPB level limits alone do not bound these operations.
  - Give the parser and framer an input budget before scanning (Recommended) - Derive the initial byte limit from the application's supported level and tighten it for NALs associated with a stream level. Reject over-budget input, counting transport padding.
  - Specify framing work as linear in bytes supplied, keep the raw-byte budget with the caller, and bound decoded syntax and retained parser state by level - This narrows the proof at the public entry point.
