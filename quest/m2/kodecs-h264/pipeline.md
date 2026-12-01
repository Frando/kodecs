# [L] Sub-frame pipeline: wavefront encoding across cores, bytes out per macroblock row

## Goal

kodecs-h264 encodes one frame on many cores without splitting it into slices:
analysis and reconstruction run as a wavefront over macroblock rows, with
entropy coding trailing behind, and the `Encoder` hands out each row's bytes
as soon as they are final. The harness shows first-byte latency well under a
frame's encode time and last-byte latency below x264 `zerolatency` with sliced
threads at the same core count, with better BD-rate than that mode.

## Plan

- A macroblock depends on its left, top-left, top, and top-right neighbors, so
  each row runs two macroblocks behind the one above it. CABAC and CAVLC are
  serial within a slice; the entropy coder follows the wavefront in raster
  order and is the stage to keep fast.
- Slices stay available for packetization (a byte cap per slice) and are
  orthogonal to the wavefront.
- Emitting bytes early: everything before the entropy coder's position is final
  except the bits CABAC hasn't flushed yet, and emulation prevention needs only
  the last two bytes of context, so hand out each completed run of whole bytes.
- Threads are a fixed pool set at construction; no per-frame spawning.

## Required

- [Inter](/quest/m2/kodecs-h264/inter.md) - the P-frame analysis the wavefront parallelizes
