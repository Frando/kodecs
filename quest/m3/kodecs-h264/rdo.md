# [L] Rate-distortion optimized decisions and trellis quantization

## Goal

kodecs-h264 chooses macroblock modes, partitions, and quantized coefficients by
rate-distortion cost, with exact CABAC bit counts and trellis quantization,
and a psychovisual term that keeps texture instead of smoothing it. Each tool
is a preset level, reported by BD-rate and speed against x264.

## Required

- [The real-time encoder](/quest/m2/kodecs-h264/README.md) - the encoder this extends, which m3 is re-planned after
