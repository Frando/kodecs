# Fuzzing kodecs-h264

Two targets:

- `stream` parses an Annex B stream's parameter sets and slice headers and checks
  that each one that parses writes back out to the same values. Its body is
  `kodecs_h264::fuzz::stream`, which the crate's tests also run over `tests/data`.
- `differential` decodes the stream with a candidate decoder and with FFmpeg, and
  fails where FFmpeg decodes it without error and the candidate's pictures differ.
  Its body is `kodecs_h264_reference::fuzz::differential`, whose
  `tests/differential.rs` replays `tests/data` and `regressions/differential/`. The
  candidate is OpenH264 until kodecs-h264 decodes, so it finds OpenH264's
  differences from FFmpeg for now, and stays out of the nightly Fuzz workflow.

```bash
just fuzz stream -- -max_total_time=300
just fuzz differential -- -max_total_time=300
```

`../tests/data` seeds the corpus with libx264 and openh264 streams; libFuzzer
writes what it discovers to `corpus/<target>/`, which `.gitignore` keeps out of git.
A crashing input goes in `regressions/` with a test that replays it.
