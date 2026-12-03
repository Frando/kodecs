# [S] Make RTMP user-control events carry the fields their type requires

## Goal

`RtmpMessage::UserControl` carries a typed event enum whose variants hold only
the payload fields required by each RTMP user-control event (stream ID, stream
ID and buffer length, or timestamp), making missing-field events unrepresentable
at compile time and removing the serializer's `debug_assert!` panics and silent
zero substitutions. Wire encoding stays unchanged. Ships in `kodecs-rtmp` 0.2.0.

## Plan

Decided 2026-12-02 (maintainer, /quest-import): ✅ replace `RtmpMessage::UserControl`'s
`event_type` and three `Option` fields with a typed event enum in `kodecs-rtmp`
0.2.0 (rejected: keeping the `Option` fields and returning a serialization
error).

- Origin: inherited from `rml_rtmp`
  ([moq-dev/kodecs#13](https://github.com/moq-dev/kodecs/pull/13)) and surfaced
  by the invariants audit
  ([moq-dev/kodecs#61](https://github.com/moq-dev/kodecs/pull/61)).
- In `kodecs-rtmp/src/messages/types/user_control.rs` and
  `kodecs-rtmp/src/messages/mod.rs`, replace `UserControlEventType` plus
  `stream_id`/`buffer_length`/`timestamp` `Option`s with a typed event enum
  (for example `UserControlEvent`: `StreamBegin(u32)`, `StreamEof(u32)`,
  `StreamDry(u32)`, `SetBufferLength { stream_id: u32, buffer_length: u32 }`,
  `StreamIsRecorded(u32)`, `PingRequest(RtmpTimestamp)`,
  `PingResponse(RtmpTimestamp)`, `BufferEmpty(u32)`, `BufferReady(u32)`).
- Update internal session constructors and match arms across `kodecs-rtmp`.
- Retain byte-level round-trip tests for every event type, including explicit
  zero values.
- Check downstream callers in `moq-dev/moq` with a local `[patch.crates-io]`
  that never lands, and document the breaking change in `kodecs-rtmp/MIGRATE.md`
  and `kodecs-rtmp/CHANGELOG.md` (`[Unreleased]`).

## Closes

- [#65](https://github.com/moq-dev/kodecs/issues/65)

## Related

- [kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) - ships the breaking RTMP changes together
