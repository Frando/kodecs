# Fuzzing kodecs-h264

One target, `stream`, parses an Annex B stream's parameter sets and slice headers and
checks that each one that parses writes back out to the same values. Its body is
`kodecs_h264::fuzz::stream`, which the crate's tests also run over `tests/data`. The
differential decoder target lives in `kodecs-h264-reference/fuzz`, apart from this crate,
so building `stream` never builds OpenH264 or binds libavcodec.

```bash
just fuzz stream -- -max_total_time=300
```

`../tests/data` seeds the corpus with libx264 and openh264 streams; libFuzzer
writes what it discovers to `corpus/<target>/`, which `.gitignore` keeps out of git.
A crashing input goes in `regressions/` with a test that replays it.
