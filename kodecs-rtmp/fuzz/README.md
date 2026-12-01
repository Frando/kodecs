# Fuzzing kodecs-rtmp

Coverage-guided fuzzing of the AMF0 decoder behind RTMP commands and script data, the
first bytes a publisher sends after the handshake.

With `cargo-fuzz` on `PATH` and Rust nightly installed through `rustup`, run
this from the workspace root.

```bash
nix develop --command just fuzz amf0
```

Extra arguments pass through to libFuzzer, so `just fuzz amf0 -- -max_total_time=300`
bounds a run, and `just fuzz --minimize amf0` shrinks the corpus instead. The Fuzz
workflow runs it nightly for five minutes, resumes from the previous run's minimized
corpus, and uploads failure inputs as workflow artifacts.

## How it fits together

The target body is not in `fuzz_targets/`; it is in kodecs-rtmp's `fuzz` module
(`src/fuzz.rs`), so `just test` replays it on the pinned stable toolchain. The shim
here also registers the counting allocator the body measures with.

`just fuzz` regenerates `seeds/` from `kodecs_rtmp::fuzz::seeds()` before each run, then
passes `corpus/<target>/` first (libFuzzer writes what it discovers to the first
directory) and `seeds/<target>/` second, so the generated seeds stay read-only. The
first input byte picks the message type (AMF3 data, AMF3 command, AMF0 data, or AMF0
command); the rest is its body.

## What the target asserts

Reading a message through the session's borrowed views and walking its values
allocates nothing during AMF0 decoding. The views refer to the message's
already-buffered bytes.

## When something fails

Fix the bug, then commit the input under `regressions/amf0/`, which
`fuzz::tests::regressions` replays as part of the normal test suite.
