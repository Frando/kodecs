# [S] Fuzz kodecs-srt's parser, connection, and listener with a peer's datagrams

## Goal

libFuzzer targets feed arbitrary datagrams, at arbitrary spacing, to
`Packet::parse`, an open `DuplexConnection` that has sent data, and a
`MultiplexListener`, and fail on a panic or on state that grows past the
buffers' own bounds. The nightly Fuzz workflow runs them, and their regressions
replay in `just test`.

## Plan

The fork's `src/tests/hostile.rs` runs the same three as proptests, 2000 cases each,
and found two panics and a wrap bug on its first runs, so coverage-guided
fuzzing should find more.

- Follow kodecs-rtmp's layout: the bodies in a `fuzz` module beside the code, a
  one-line shim each in `fuzz/fuzz_targets/`, and `fuzz.yml`'s matrix.
- Seed from libsrt: capture an ffmpeg caller's and an `srt-live-transmit`
  listener's handshakes, data, ACKs, NAKs, and drop requests. Random bytes
  rarely get past the header.
- Steer the connection toward its buffers: data and ACK sequence numbers near
  the send window, and NAK and drop ranges across the 31-bit wrap.
