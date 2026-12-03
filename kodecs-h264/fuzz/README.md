# Fuzzing kodecs-h264

One target, `stream`, parses an Annex B stream's parameter sets and slice headers
and checks that each one that parses writes back out to the same values. Its body
is `kodecs_h264::fuzz::stream`, which the crate's tests also run over `tests/data`.

```bash
nix develop --command just fuzz stream -- -max_total_time=300
```

`kodecs-h264/tests/data` seeds the corpus with libx264 and openh264 streams.
The fuzzer writes what it discovers to `corpus/stream/`, which `.gitignore` keeps out of git.
A crashing input, once fixed, goes in `regressions/stream/` (empty until the first), which `just test` replays.
