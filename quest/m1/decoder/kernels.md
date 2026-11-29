# [M] Kani proves the scalar kernels equal the spec's equations

## Goal

For every input, Kani proves the scalar Rust inverse transforms, deblocking
filter, and sub-pixel interpolation compute exactly what the H.264 spec's
equations give. A differential fuzz, run under sanitizers, checks each
assembly kernel against its scalar twin, including at the edges of its
memory contract.

## Plan

- These are small, pure functions over bounded integers, which is where
  Kani finishes quickly. Each harness states its bound. A proof that stops
  finishing gets narrowed openly, never dropped or given a longer timeout.

## Required

- [Baseline](/quest/m1/decoder/baseline.md) - the scalar kernels and assembly calls this proves
