# [XS] Serialize RTMP playback startup packets in send order

## Goal

`ServerSession::accept_play_request` serializes `NetStream.Play.Reset` before
`NetStream.Play.Start` (matching the order in which the packets are returned),
so chunk header compression preserves the message stream ID and timestamp on
both status messages. No public API or wire-format change.

## Plan

Decided 2026-12-02 (maintainer, /quest-import): ✅ serialize `NetStream.Play.Reset`
before `NetStream.Play.Start` so serialization order matches send order
(rejected: dropping the issue).

- Origin: inherited from `rml_rtmp` when `kodecs-rtmp` moved in
  ([moq-dev/kodecs#13](https://github.com/moq-dev/kodecs/pull/13)), noticed while
  auditing session timestamps ([moq-dev/kodecs#51](https://github.com/moq-dev/kodecs/pull/51),
  [moq-dev/kodecs#61](https://github.com/moq-dev/kodecs/pull/61)).
- In `kodecs-rtmp/src/sessions/server/mod.rs`, `accept_play_request` currently
  serializes `stream_begin`, `start`, `data1`, `data2`, and `reset`, then
  returns `[reset, stream_begin, start, data1, data2]`. Because `start` and
  `reset` share chunk stream 6, the serializer compresses `reset` against
  `start` (which already carries `stream_id`), while the client decodes `reset`
  first against the earlier `createStream` `_result` on stream 0.
- Serialize the packets in the exact order they are returned (`reset`,
  `stream_begin`, `start`, `data1`, `data2`).
- Extend the playback acceptance test to verify the decoded message stream ID
  and timestamps on both `NetStream.Play.Reset` and `NetStream.Play.Start`
  after advancing time between `createStream` and `play`.

## Closes

- [#58](https://github.com/moq-dev/kodecs/issues/58)
