# [L] Spike: Verus proves the parameter-set and slice-header parsers, and one global_asm kernel sits behind a proven contract

## Goal

Within days, answer whether the [root goal's](/quest/README.md) proofs and
kernel approach are practical:

- Parse SPS, PPS, and slice headers from arbitrary bytes. Verus proves the
  parsers never panic, never overflow, and size every buffer they imply
  within the stream's level limits (frame size, DPB size, reference counts),
  rejecting anything over them.
- Write one kernel, luma 6-tap motion compensation, three ways: scalar Rust,
  `core::arch` AVX2 intrinsics, and AVX2 `global_asm!`, picked at startup by
  CPU features. Its memory footprint is a written contract, and Verus proves
  the call site meets it for every motion vector, including ones pointing
  outside the reference picture. A test compares each against the scalar twin.
- Measure each version's speed, and the cost of the Rust call around the
  assembly. rav1d found dav1d's assembly ran slower from Rust because Rust put
  more on the stack.

Record a verdict, in the [decoder epic's](/quest/m1/decoder/README.md) Plan,
on whether to continue and what to change: verification time, the ratio of
proof lines to code lines, where Verus struggled, and whether `global_asm!`
beat intrinsics by enough to justify hand-written assembly for the hot kernels.

## Plan

- Use Verus for unbounded proofs and Kani for bounded parts that Verus finds
  awkward, such as the Exp-Golomb bit reader. Verus is in `nix develop .#verus`
  (`nix/verus.nix`); add Kani to the flake the same way, and a `just verify`
  recipe running both. moq already uses both, and its
  `quest/m4/codec-kani.md` has Kani harness patterns worth copying.
- Prove first where hostile input has the most leverage: reference counts
  and indices in parameter sets and slice headers, and motion vectors past
  the picture edge.
- Throwaway is fine; reuse what survives in the decoder.

## Hosts

- linux - Verus's release is Linux only
