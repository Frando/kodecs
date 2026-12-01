# [L] Macroblock-tree rate control and adaptive quantization

## Goal

kodecs-h264 spends bits where later frames reuse them: the lookahead estimates how
much each block is referenced and lowers its QP accordingly, combined with
variance-based adaptive quantization. BD-rate by SSIM and VMAF is reported
against x264.

## Required

- [B-frames](/quest/m3/kodecs-h264/bframes.md) - the lookahead this propagates costs through
