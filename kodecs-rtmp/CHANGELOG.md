# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `ClientSession::publish_data` sends a raw AMF0 data payload on the publishing stream,
  such as script data relayed from another session.

### Changed

- `ServerSessionEvent::DataReceived { data, timestamp }` carries every data message on
  the publishing stream as received, replacing `StreamMetadataChanged`.
- `ClientSessionEvent::UnhandleableOnStatusCode` gains `error`, whether the status level
  was `error`; an error level wins over any code, a start code included.
- Sessions read no clock and drop the `kio` dependency: `ServerSession::new` and every
  session method that may originate a message take the caller's `now: RtmpTimestamp`
  first, which stamps those messages and pings. Pass monotonic milliseconds from an epoch
  of your choosing (such as the session's start), wrapped modulo 2^32.
- A repeated `NetStream.Publish.Start` while publishing is a no-op instead of a session
  error.

## [0.1.0]

First release: the RTMP handshake, chunk codec, AMF0, and client and server session
state machines that moq-dev/moq's `moq-rtmp` vendored as its `rml` module, a fork of
rml_rtmp and rml_amf0 hardened for untrusted input. Sessions stamp messages from kio's
ambient clock, so a simulated clock drives them in tests.

### Fixed

- Acknowledgements carry the cumulative bytes received, modulo 2^32, as RTMP defines,
  instead of the bytes since the previous acknowledgement.
- `ChunkSerializer::set_max_chunk_size` refuses 0.
