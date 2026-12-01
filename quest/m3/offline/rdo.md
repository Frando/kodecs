# [L] Rate-distortion optimized decisions and trellis quantization

## Goal

kodecs-h264 chooses macroblock modes, partitions, and quantized coefficients by
rate-distortion cost, with exact CABAC bit counts and trellis quantization,
and a psychovisual term that keeps texture instead of smoothing it. Each tool
is a preset level, reported by BD-rate and speed against x264.
