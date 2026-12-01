# [L] Decode Constrained Baseline

## Goal

kodecs-h264 decodes Constrained Baseline streams: CAVLC, I and P slices, intra and
inter prediction, deblocking, and reference picture management (sliding
window and memory management commands). Every Constrained Baseline
conformance stream matches bit for bit. Verus proves the parsers and
reference picture management bound work and allocation by the level limits on
any input, and that every kernel call meets its contract. The differential
fuzz runs clean.

## Plan

- Reference picture management is where proofs get hardest: commands can
  name pictures that don't exist, and lists can be reordered to indices
  past the end. Error on both; don't conceal.
- A resolution change mid-stream reallocates through the same proven
  sizing as the first parameter set.
- Land the CPU-feature dispatch here: a table of kernel function pointers
  chosen once at startup, with a scalar twin for every entry and a test
  comparing each SIMD version against it. Scalar kernels are enough to pass
  conformance; [speed](/quest/m1/kodecs-h264/decoder/speed.md) adds the fast ones.
- Follow the architecture in the [decoder epic's](/quest/m1/kodecs-h264/decoder/README.md)
  Plan, and its spike verdict.
- Luma motion compensation starts from `kodecs-h264-spike/`'s `mc` module:
  the written kernel contract, the Verus-proven `predict` with edge
  emulation, and the scalar, intrinsics, and `global_asm!` kernels with the
  tests comparing them. Move it and its proofs in, converting the proofs from
  `verus! {}` blocks to the erased proof attributes
  [parsers](/quest/m1/kodecs-h264/parsers.md) records, so kodecs-h264 gains no
  `vstd` dependency. Then delete the spike crate and drop it from
  `just verify`, which keeps verifying kodecs-h264.

## Required

- [Harness](/quest/m1/kodecs-h264/harness.md) - the conformance and differential tests this must pass
- [Parsers](/quest/m1/kodecs-h264/parsers.md) - the proven parameter-set and slice-header parsers this decodes with
