# [M] Benchmark kodecs-h264 decoding on real camera and screen captures from x264 and hardware encoders

## Goal

`just bench` decodes, beside the conformance streams it already does, real camera
and screen captures encoded by x264 and by hardware encoders (NVENC,
VideoToolbox, VA-API) at Baseline, Main, and High, 720p and 1080p, including
single-slice and many-slice live streams, through every decoder in
`kodecs-h264-harness/benches/decode.rs`. Every clip, raw and encoded, is free to
redistribute and fetched by URL and sha256, as the conformance streams are; the
[encoder harness](/quest/m2/kodecs-h264/harness.md) reuses the raw captures as input.

## Plan

- The conformance streams are mostly QCIF and CIF from 2003-2008 encoders, so
  they say little about live 720p and 1080p decoding; these clips are the
  numbers the [decoder](/quest/m1/kodecs-h264/decoder/README.md) is tuned on.
- Raw sources must be free to redistribute: check each clip's license (Xiph's
  test media, CC BY films such as Tears of Steel), and record screen captures
  for the purpose (an IDE, slides, scrolling text, a game) under CC0.
- x264 clips can be encoded reproducibly from a pinned x264 in the dev shell;
  hardware encoders' output depends on the GPU and driver, so encode those once
  on hosts that have them (`every-host --list`) and host the result.
- Generalize `conformance::Archive` into a fetched-and-pinned clip that is a
  bitstream alone, without a reference output, rather than adding a second
  fetch path.

## Waiting

- Maintainer: Where should the encoded benchmark clips and raw captures (likely several GB) be hosted, so `just bench` fetches them by URL and sha256?
  - A GitHub release on moq-dev/kodecs (Recommended) - public, free, stable URLs, no new infrastructure; assets cap at 2 GiB each
  - A public bucket Kixel already runs - no size cap, but a bill and credentials to manage
  - Git LFS in this repository - versioned beside the code, but LFS bandwidth quotas bite every cold clone
