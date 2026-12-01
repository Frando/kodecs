# [S] Fuzz kodecs-rtmp's sessions and chunk decoder with a peer's bytes

## Goal

A `session` fuzz target feeds arbitrary bytes, split into arbitrary reads, to a
`ServerSession` and a `ClientSession` after the handshake, and to the
`Handshake`, and fails on a panic, on an error the session should have
returned instead, or on buffered state that grows past the session's own
bounds. The nightly Fuzz workflow runs it beside `amf0` and `stream`, and its
regressions replay in `just test`.

## Plan

Found by the [tests audit](https://github.com/moq-dev/kodecs/pull/24): the only
RTMP target, `amf0`, decodes a single message's AMF0 body. The chunk
deserializer, the message decoders, and both session state machines are the
first code a remote publisher or server reaches, and only unit tests cover
them, with 85-87% of each session's lines run.

- Follow `amf0`'s layout: the body in `src/fuzz.rs` beside it, seeds from
  `fuzz::seeds()`, and a one-line shim in `fuzz/fuzz_targets/`. Today's seeds
  are AMF0 bodies only, so capture an OBS publish and an ffmpeg play (both
  directions, after the handshake) and add them as `session` seeds; nothing
  past the chunk layer is reached without them.
- Drive the session through `accept_request` whenever it raises a request, so
  inputs reach the publishing and playing states rather than stopping at
  authorization.
- Assert the bounds the chunk deserializer already promises (its assembly byte
  cap) rather than inventing new ones.
- Add `session` to `fuzz.yml`'s matrix.
