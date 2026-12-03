# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- The chunk codecs, session configs, `StreamMetadata`, and `MessagePayload` implement
  `Default`. Use `amf0::Values::is_empty` to check for unread fields.

- `ClientSession::publish_data` sends a raw AMF0 data payload on the publishing stream,
  such as script data relayed from another session.

### Changed

- `ClientSession::new` returns the session directly, and handshake packet generation
  returns bytes directly. Publishing uses `PublishMode` on both sides.
- Both session error enums wrap chunk and message errors in a `Codec` variant.
  Match its inner `sessions::CodecError` to identify the failing operation.
- Removed unused events, error variants, and owned AMF0 getters. See [MIGRATE.md](MIGRATE.md).

- Client and server sessions take caller-supplied elapsed time on methods that
  generate messages. The crate drops its normal and dev dependencies on `kio`.
  See [MIGRATE.md](MIGRATE.md) for the new signatures.
- `ServerSessionEvent::DataReceived { data, timestamp }` carries every data message on
  the publishing stream as received, replacing `StreamMetadataChanged`.
- `ClientSessionEvent::UnhandleableOnStatusCode` gains `error`, whether the status level
  was `error`; an error level wins over any code, a start code included.
- A repeated `NetStream.Publish.Start` while publishing is a no-op instead of a session
  error.
- `ClientSessionEvent::ConnectionRequestAccepted` is now a struct variant with
  the server's Enhanced RTMP `caps_ex`, `video_fourccs`, and `audio_fourccs`.
  See [MIGRATE.md](MIGRATE.md) for how to update match arms.
- `RtmpTimestamp` removes `Ord` and `PartialOrd`, including ordering against
  `u32`. Use `cmp_adjacent` for wrap-aware comparisons. It returns `None` for
  values exactly half a cycle apart.
- `RtmpMessage::UserControl` now carries a `UserControlEvent` with the fields
  required by each event. See [MIGRATE.md](MIGRATE.md) for updated constructors
  and match arms.

- `ServerSessionEvent::ConnectionRequested::app_name` is the `connect` app exactly as the
  client sent it, without popping a trailing `/`, so a server can refuse the
  `rtmp://host/demo//cam` alias of `rtmp://host/demo/cam`. See [MIGRATE.md](MIGRATE.md).

### Fixed

- Malformed or premature play requests return `NetStream.Play.Failed` in `_error`.
- Invalid publish requests return a failure code in `_error`. Invalid stream names use
  `NetStream.Publish.BadName`. Invalid modes and connection state use `NetStream.Publish.Failed`.

- The chunk writer sends a header for a message with an empty payload.
- Encoding or decoding a `SetChunkSize` control message rejects zero, matching the chunk codec.

## [0.1.0]

First release: the RTMP handshake, chunk codec, AMF0, and client and server session
state machines that moq-dev/moq's `moq-rtmp` vendored as its `rml` module, a fork of
rml_rtmp and rml_amf0 hardened for untrusted input. Sessions stamp messages from kio's
ambient clock, so a simulated clock drives them in tests.

### Fixed

- Acknowledgements carry the cumulative bytes received, modulo 2^32, as RTMP defines,
  instead of the bytes since the previous acknowledgement.
- `ChunkSerializer::set_max_chunk_size` refuses 0.
