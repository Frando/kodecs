# [L] Decode Constrained Baseline with every safety proof

## Goal

k264 decodes Constrained Baseline streams: CAVLC, I and P slices, intra and
inter prediction, deblocking, and reference picture management (sliding
window and memory management commands). Every Constrained Baseline
conformance stream matches bit for bit. Verus proves the code never panics,
never touches memory out of bounds, and bounds work and allocation by the
level limits on any input.

## Plan

- Reference picture management is where proofs get hardest: commands can
  name pictures that don't exist, and lists can be reordered to indices
  past the end. Error on both; don't conceal.
- A resolution change mid-stream reallocates through the same proven
  sizing as the first parameter set.

## Required

- [Harness](/quest/m0/harness.md) - the conformance and differential tests this must pass
- [Spike](/quest/m0/spike.md) - the parsers and kernel contract this builds on, and its verdict
