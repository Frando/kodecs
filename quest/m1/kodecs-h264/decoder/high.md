# [M] Decode High profile: 8x8 transform and scaling matrices

## Goal

kodecs-h264 decodes progressive 8-bit 4:2:0 High profile streams: the 8x8
transform, 8x8 intra prediction, and scaling matrices. Every in-scope High
conformance stream matches bit for bit, and the safety proofs still hold.
Hardware encoders default to High, so this is the profile real streams use.

## Required

- [Main](/quest/m1/kodecs-h264/decoder/main.md) - CABAC and B slices, which High streams use
