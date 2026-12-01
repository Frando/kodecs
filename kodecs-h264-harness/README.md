# kodecs-h264-harness

Checks H.264 decoders bit for bit and benchmarks them, for kodecs-h264. Unpublished: it links
OpenH264 (built from source) and the system's FFmpeg libavcodec, which kodecs-h264 never does.

- `tests/conformance.rs` decodes every ITU-T H.264.1 conformance stream in kodecs-h264's scope
  (Baseline, Main, and High; progressive, 8-bit, 4:2:0), listed with their sha256 in
  [`conformance.txt`](conformance.txt), and fails on the first picture that differs from the
  stream's reference output. Until kodecs-h264 decodes, it runs FFmpeg and OpenH264, each
  with the exact list of streams it fails.
- `kodecs-h264/fuzz`'s `differential` target feeds the same bytes to a candidate decoder and to
  FFmpeg, failing on every error it detects, and fails where FFmpeg decodes cleanly and the
  candidate's pictures differ. `tests/differential.rs` replays its checked-in corpus.
- `benches/decode.rs` times each decoder over the same streams with
  [swole](https://github.com/kixel-ai/swole), recording each picture's latency from its last
  input byte. `just bench` runs it.

Every decoder sits behind the `Decoder` trait, fed one access unit at a time, split from the
stream by `access_units` as 7.4.1.2.3 and 7.4.1.2.4 say.

The archives are fetched from the ITU with `curl` the first time a test or benchmark needs
them, 1.6 GB in all, into `$KODECS_H264_CONFORMANCE`, else
`$XDG_CACHE_HOME/kodecs-h264/conformance`, else `~/.cache/kodecs-h264/conformance`.
