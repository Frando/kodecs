# kodecs-h264-reference

OpenH264 (built from source) and FFmpeg's libavcodec as reference H.264 decoders for
kodecs-h264, behind [`kodecs-h264-harness`](../kodecs-h264-harness)'s `Decoder` trait.
Unpublished, and outside the workspace's default members, so `just ci` never builds them;
`just reference` lints and tests this crate, and the nightly runs it.

- `tests/conformance.rs` checks both against every conformance stream, each with the exact
  list of streams it fails, so one that starts passing fails the test too.
- `kodecs-h264/fuzz`'s `differential` target feeds the same bytes to a candidate decoder and to
  FFmpeg failing on every error it detects, and fails where FFmpeg decodes cleanly and the
  candidate's pictures differ. Its body is `fuzz::differential`; `tests/differential.rs`
  replays its checked-in corpus.
- `benches/decode.rs` times each decoder over the same streams with
  [swole](https://github.com/kixel-ai/swole), recording each picture's latency from its last
  input byte: `just bench -- -p kodecs-h264-reference`.
