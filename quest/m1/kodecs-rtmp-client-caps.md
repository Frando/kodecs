# [S] kodecs-rtmp exposes server Enhanced RTMP capabilities on ConnectionRequestAccepted

## Goal

`ClientSession` parses the server's `connect` `_result` command object and
exposes its Enhanced RTMP capability advertisement on
`ClientSessionEvent::ConnectionRequestAccepted` (`caps_ex: u32`,
`video_fourccs: Option<FourCcSupport>`, `audio_fourccs: Option<FourCcSupport>`),
distinguishing classic RTMP servers (no advertisement, `None`) from explicit
capability maps (`Some`, accepting `CanDecode | CanForward`), so push callers
can select a playable rendition.

Non-goals: changing `moq-rtmp`'s dialer or rendition selection (filed in
[moq-dev/moq#10312](https://github.com/moq-dev/moq/issues/10312)), changing
`ServerSession`'s capability parsing, or adding capability negotiation outside
the `connect` `_result` command object.

## Plan

Decided 2026-12-01 (maintainer, /quest-import of
[#41](https://github.com/moq-dev/kodecs/issues/41)): ✅ expose typed
`caps_ex: u32` plus `Option<FourCcSupport>` for video and audio on
`ClientSessionEvent::ConnectionRequestAccepted`, matching `CanDecode | CanForward`
bits in `*FourCcInfoMap` (rejected: a per-codec `FourCcInfoMask` map adding a
second capability type beside `ServerSession`'s `FourCcSupport`; raw
`HashMap<String, Amf0Value>` pushing Enhanced RTMP parsing onto every caller).

Guidance:

- In `kodecs-rtmp/src/sessions/client/mod.rs`, stop discarding `object: _` on
  `Amf0Message::Command` in `handle_input` and pass the command object to
  `handle_amf0_command_success_result` for
  `OutstandingTransaction::ConnectionRequested`.
- Extract and share the Enhanced RTMP parsing helpers (`capsEx`, `fourCcList`,
  `videoFourCcInfoMap`, `audioFourCcInfoMap`) between `ServerSession` and
  `ClientSession` in `sessions/`, parameterized by the accepted
  `FourCcInfoMask` bitmask:
  - `ServerSession` keeps `FOURCC_CAN_DECODE` (`0x01`) for a player's `connect`.
  - `ClientSession` accepts `FOURCC_CAN_DECODE | FOURCC_CAN_FORWARD` (`0x01 | 0x04`)
    for an ingest server's `connect` `_result`, since forwarding gateways (such
    as `moq-rtmp`'s listener) advertise `CanForward` (`0x04`) without `CanDecode`.
- Distinguish classic RTMP from an explicit capability map per media kind:
  - `video_fourccs` is `None` when neither `fourCcList` nor `videoFourCcInfoMap`
    appears on the `_result` command object, and `Some(support)` when either
    appears (including an explicit empty map or entries carrying only
    `CanEncode` / `0`, which produce `Some(FourCcSupport::default())`).
  - `audio_fourccs` follows the same rule with `fourCcList` and
    `audioFourCcInfoMap`.
  - `caps_ex` defaults to `0` when absent or non-numeric, matching `ServerSession`.
  - `FourCcSupport` is already exported at `kodecs_rtmp::sessions::FourCcSupport`.
- Unit tests covering:
  - Classic RTMP `_result` with no Enhanced RTMP fields (`caps_ex == 0`,
    `video_fourccs == None`, `audio_fourccs == None`).
  - Forwarding ingest (`CanForward = 0x04`), transcoding ingest
    (`CanDecode = 0x01`), combined mask, wildcard `"*"`, and `fourCcList`.
  - Explicit empty map (`{}`) and `CanEncode`-only (`0x02`) or `0` entries
    yielding `Some(FourCcSupport::default())` rather than `None`.
  - Malformed or hostile `_result` command objects (non-object, negative or NaN
    `capsEx`, invalid FourCC lengths, duplicate keys where the last value wins).
- Document the breaking enum change (`ClientSessionEvent::ConnectionRequestAccepted`
  unit variant to struct variant) in `kodecs-rtmp/MIGRATE.md` (sharing the
  `0.2.0` release window with [kodecs-rtmp trim](/quest/m1/kodecs-rtmp-trim.md)
  and [kodecs-rtmp caller-supplied time](/quest/m1/kodecs-rtmp-time.md)).

Public API: breaking change on `ClientSessionEvent::ConnectionRequestAccepted`
(adds `caps_ex`, `video_fourccs`, and `audio_fourccs`). Wire: none.

## Closes

- [#41](https://github.com/moq-dev/kodecs/issues/41)

## Related

- [kodecs-rtmp trim](/quest/m1/kodecs-rtmp-trim.md) - shares the 0.2.0 breaking release
- [kodecs-rtmp caller-supplied time](/quest/m1/kodecs-rtmp-time.md) - shares the 0.2.0 breaking release
