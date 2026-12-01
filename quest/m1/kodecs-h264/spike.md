# [L] Spike: Verus proves new parameter-set and slice-header parsers, and one global_asm kernel sits behind a proven contract

## Goal

Within days, answer whether the [root goal's](/quest/m1/kodecs-h264/README.md) proofs and
kernel approach are practical:

- Write a new bit reader and SPS, PPS, and slice-header parsers, shaped for
  proof from the start rather than following the existing cros-codecs-derived
  ones. Verus proves they never panic, never overflow, and size every buffer
  they imply within the stream's level limits (frame size, DPB size,
  reference counts), rejecting anything over them. A differential fuzz target
  feeds the same bytes to the new parsers and the existing ones and fails
  where they disagree; each difference is a bug in one of them, or a spec
  violation the old parser accepted, recorded either way.
- Write one kernel, luma 6-tap motion compensation, three ways: scalar Rust,
  `core::arch` AVX2 intrinsics, and AVX2 `global_asm!`, picked at startup by
  CPU features. Its memory footprint is a written contract, and Verus proves
  the call site meets it for every motion vector, including ones pointing
  outside the reference picture. A test compares each against the scalar twin.
- Measure each version's speed, and the cost of the Rust call around the
  assembly. rav1d found dav1d's assembly ran slower from Rust because Rust put
  more on the stack.

Record a verdict, in the [decoder epic's](/quest/m1/kodecs-h264/decoder/README.md) Plan,
on whether to continue and what to change: verification time, the ratio of
proof lines to code lines, where Verus struggled, and whether `global_asm!`
beat intrinsics by enough to justify hand-written assembly for the hot kernels.

## Plan

- Use Verus for unbounded proofs and Kani for bounded parts that Verus finds
  awkward, such as the Exp-Golomb bit reader. Add a Linux `.#verus` dev shell
  to kodecs's flake ([#2's `nix/verus.nix`](https://github.com/moq-dev/kodecs/blob/a3d21b88fe2a2d3fd645c18a060f53cd79254267/nix/verus.nix), from kio, is a starting point;
  Verus pins its own Rust toolchain, so keep that shell separate from the
  default one), Kani the same way, and a `just verify` recipe running both.
  If the verdict is to continue, add `just verify` to the merge queue's gate,
  so a change that breaks a proof cannot land. moq already uses both, and its
  `quest/m4/codec-kani.md` has Kani harness patterns worth copying.
- Prove first where hostile input has the most leverage: reference counts
  and indices in parameter sets and slice headers, and motion vectors past
  the picture edge.
- Throwaway is fine; what survives seeds [parsers](/quest/m1/kodecs-h264/parsers.md), which finishes them.

## Hosts

- linux - Verus's release is Linux only
