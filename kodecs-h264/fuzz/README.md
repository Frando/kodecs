# Fuzzing kodecs-h264

One target, `stream`, parses an Annex B stream's parameter sets and slice headers
and checks that each one that parses writes back out to the same values. Its body
is `kodecs_h264::fuzz::stream`, which the crate's tests also run over `tests/data`.

```bash
cd kodecs-h264/fuzz
cargo +nightly fuzz run stream ../tests/data -- -max_total_time=300
```

`../tests/data` seeds the corpus with libx264 and openh264 streams; libFuzzer
writes what it discovers to `corpus/stream/`, which `.gitignore` keeps out of git.
A crashing input, once fixed, goes in `regressions/stream/` (empty until the first), which `just test` replays.
