# [L] kodecs-rtmp drops its dead API and shares one connection core between client and server

## Goal

kodecs-rtmp's sessions, messages, and handshake carry no public item nothing
constructs or reads, client and server sessions share their connection
plumbing instead of copying it, and tests decode AMF0 through the same path
production does. Breaking changes ship as one version with a `MIGRATE.md`.

## Plan

Decided 2026-12-01 (maintainer, /quest-run): ✅ trim the unused public API now, with the private simplification, as one 0.2.0 (rejected: private simplification only).

Found by the code audit ([moq-dev/kodecs#23](https://github.com/moq-dev/kodecs/pull/23)) (2026-11-30), which lifted the
crate's blanket lint allow and fixed only private, mechanical findings.
moq-dev/moq reaches the crate through
[moq-dev/moq#10053](https://github.com/moq-dev/moq/pull/10053) (`quest/m2/kodecs/ktmp`),
which formats every error with `{e:?}` and matches no error variant, so most of
the breakage below costs it nothing.

Private, landing without a decision:

- Client and server repeat the acknowledgement block, `get_epoch`, ping
  responses, and the `into_message_payload` then `serialize` pair (15 times in
  the client, 21 in the server). A private connection struct holding the
  serializer, deserializer, and ack counters (plus the clock only if
  [kodecs-rtmp caller-supplied time](/quest/m1/kodecs-rtmp-time.md) has not
  removed it yet) removes about 150 lines.
- `StreamMetadata` to AMF0 properties is written twice (server `send_metadata`,
  client `publish_metadata`); add one `to_properties` beside
  `apply_metadata_values`.
- Near-identical private pairs: client and server `handle_audio_data` /
  `handle_video_data`, client `stop_playback` / `stop_publishing`, and the
  shared preamble of the server's `handle_command_publish` / `handle_command_play`.
  Inline the server's one-line `handle_abort_message`,
  `handle_acknowledgement_message`, `handle_set_chunk_size`,
  `handle_set_peer_bandwidth`, and `handle_window_acknowledgement`.
- `messages/types/{abort,acknowledgement,window_acknowledgement_size}.rs` share
  one u32 body, and `audio_data.rs` / `video_data.rs` are identity functions;
  fold them into `message_payload.rs`.
- `MessagePayload::to_rtmp_message` decodes AMF0 only under `#[cfg(test)]`
  (types 15, 17, 18, 20) and returns `InvalidMessageFormat` in release builds,
  so the session tests exercise a decoder production never runs. Move the
  owned decode into a test helper built on `MessagePayload::amf0`.
- `chunk_io/serializer.rs`: the 2- and 3-byte CSID branches are unreachable
  (`get_csid_for_message_type` returns 2 to 6), and the slicing loop is
  `chunks(max_chunk_size)`.
- `test_utils/assert_vec_match_macro.rs` (113 lines) has one call site
  (`sessions/server/tests.rs`); replace it with a `matches!` assertion.
- `handle_command_publish` answers bad arguments with `_error` code
  `NetStream.Publish.Start` (inherited from rml); use
  `NetStream.Publish.BadName` or the code the failure names, and test it.

Public, breaking:

- Never constructed: `ServerSessionEvent::{ClientChunkSizeChanged,
  ReleaseStreamRequested}`, `ServerSessionError::InvalidOutstandingRequest`,
  `HandshakeError::{NonZeroedTimeInPacket1, IncorrectPeerTime,
  IncorrectRandomData, InvalidP2Packet, Io}`.
- Infallible but returns `Result`: `Handshake::generate_outbound_p0_and_p1`;
  `ClientSession::new` also returns an always-empty `Vec` (return `Self`).
- Unread: the owned `Amf0Value::{get_number, get_boolean, get_string,
  get_object_properties}`; every caller uses the borrowed `Value` getters.
- Duplicate enums: client `PublishRequestType` and server `PublishMode` are the
  same three variants; keep `PublishMode` (moq uses `PublishRequestType::Live`).
- `io::Error` variants on serializers that write only to a `Vec`
  (`Amf0SerializationError::BufferWriteError`, `MessageSerializationError::Io`,
  `ChunkSerializationError::Io`) and `ChunkDeserializationError::Io`; drop them
  once the serializers are infallible. `MessageDeserializationError::Io` stays:
  short control payloads reach it.
- Missing: `Default` for the types with an argument-free `new()`
  (`ChunkSerializer`, `ChunkDeserializer`, `MessagePayload`, both session
  configs, `StreamMetadata`) and `amf0::Values::is_empty`; add them (additive)
  and drop the crate-level `#![expect]` in `lib.rs` that stands in for them.
- Optional: merge `ServerSessionError` and `ClientSessionError`'s four shared
  `#[from]` wrappers.

Check moq-dev/moq with a local `[patch.crates-io]` that never lands, update
`kodecs-rtmp/MIGRATE.md` and `kodecs-rtmp/CHANGELOG.md` (`[Unreleased]`), and
bump the version in `moq-dev/moq` once
[kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) publishes.

## Related

- [kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) - holds the 0.2.0 publish until all three breaking quests land
- [kodecs-rtmp caller-supplied time](/quest/m1/kodecs-rtmp-time.md) - shares the 0.2.0 breaking release and drops the session clock
- [kodecs-rtmp client capabilities](/quest/m1/kodecs-rtmp-client-caps.md) - shares the 0.2.0 breaking release
