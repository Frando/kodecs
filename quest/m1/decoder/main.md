# [L] Decode Main profile: CABAC, B slices, and weighted prediction

## Goal

k264 decodes progressive Main profile streams: CABAC entropy decoding, B
slices with spatial and temporal direct modes, and weighted prediction.
Every progressive Main conformance stream matches bit for bit, and the
safety proofs still hold.

## Required

- [Baseline](/quest/m1/decoder/baseline.md) - the decoding core this extends
