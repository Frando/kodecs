# [L] Spike: Verus proves the parameter-set and slice-header parsers, and one assembly kernel sits behind a proven contract

## Goal

Within days, answer whether the [root goal's](/quest/README.md) proofs are
practical:

- Parse SPS, PPS, and slice headers from arbitrary bytes. Verus proves the
  parsers never panic, never overflow, and size every buffer they imply
  within the stream's level limits (frame size, DPB size, reference counts),
  rejecting anything over them.
- Call one OpenH264 assembly kernel, luma motion compensation, from Rust.
  Its memory footprint is a written contract, and Verus proves the call
  site meets it for every motion vector, including ones pointing outside
  the reference picture.
- Measure the cost of calling the kernel from Rust compared with from C++.
  rav1d found the same assembly ran slower from Rust because Rust put more
  on the stack.

Record a verdict, in the [decoder epic's](/quest/m1/decoder/README.md) Plan,
on whether to continue and what to change: verification time, the ratio of
proof lines to code lines, and where Verus struggled.

## Plan

- Use Verus for unbounded proofs and Kani for bounded parts that Verus finds
  awkward, such as the Exp-Golomb bit reader. Moq already uses both, and its
  `quest/m4/codec-kani.md` has Kani harness patterns worth copying.
- Prove first where hostile input has the most leverage: reference counts
  and indices in parameter sets and slice headers, and motion vectors past
  the picture edge.
- Throwaway is fine; reuse what survives in the decoder.
