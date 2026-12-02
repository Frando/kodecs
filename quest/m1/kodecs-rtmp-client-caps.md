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
- If the `_result` command object is not an AMF0 object (for example `Null`,
  which classic servers may send), still accept the connection and report
  `caps_ex = 0`, `video_fourccs = None`, and `audio_fourccs = None` (never
  return `ClientSessionError`).
- Extract and share the Enhanced RTMP parsing helpers (`capsEx`, `fourCcList`,
  `videoFourCcInfoMap`, `audioFourCcInfoMap`) between `ServerSession` and
  `ClientSession` in `sessions/`, parameterized by the accepted
  `FourCcInfoMask` bitmask:
  - `ServerSession` keeps `FOURCC_CAN_DECODE` (`0x01`) for a player's `connect`.
  - `ClientSession` accepts `FOURCC_CAN_DECODE | FOURCC_CAN_FORWARD` (`0x01 | 0x04`)
    for an ingest server's `connect` `_result`, since forwarding gateways (such
    as `moq-rtmp`'s listener) advertise `CanForward` (`0x04`) without `CanDecode`.
- Distinguish classic RTMP (`None`) from an explicit capability allow-list
  (`Some`) per media kind, treating AMF0 `Null` and `Undefined` property values
  as absent:
  - `video_fourccs`: if `videoFourCcInfoMap` is present (and not `Null` or
    `Undefined`), use it directly (do not union `fourCcList` over it, so an
    encode-only entry in the map is not overridden by `fourCcList`) and return
    `Some(support)`. Otherwise, if `fourCcList` is present (and not `Null` or
    `Undefined`), parse it as `Some(support)`. Otherwise return `None`.
  - `audio_fourccs`: `Some(support)` only when `audioFourCcInfoMap` is present
    (and not `Null` or `Undefined`), otherwise `None`. Do not populate
    `audio_fourccs` from `fourCcList`, because Enhanced RTMP v1 `fourCcList`
    commonly advertises video codecs only and would otherwise appear to refuse
    legacy audio.
  - `Some(support)` represents the server's explicit codec allow-list for that
    media kind (including an explicit empty map or entries carrying only
    `CanEncode` / `0`, which yield `Some(FourCcSupport::default())`); `None`
    means no Enhanced RTMP capability field was advertised for that media kind
    (classic RTMP fallback).
  - `caps_ex` defaults to `0` when absent or non-numeric, matching `ServerSession`.
  - `FourCcSupport` is already exported at `kodecs_rtmp::sessions::FourCcSupport`.
- Unit tests covering:
  - Classic RTMP `_result` with no Enhanced RTMP fields or a non-object (`Null`)
    command object (`caps_ex == 0`, `video_fourccs == None`, `audio_fourccs == None`).
  - Forwarding ingest (`CanForward = 0x04`), transcoding ingest
    (`CanDecode = 0x01`), combined mask, wildcard `"*"`, and `fourCcList`
    (verifying `fourCcList` alone sets `video_fourccs = Some(...)` and leaves
    `audio_fourccs == None`).
  - Precedence: `videoFourCcInfoMap: { "hvc1": 2 }` alongside
    `fourCcList: ["hvc1"]` yields `video_fourccs == Some(FourCcSupport::default())`.
  - `videoFourCcInfoMap: null` or `undefined` treated as `None`, whereas an
    explicit empty object `{}` or `CanEncode`-only (`0x02`) / `0` entries yield
    `Some(FourCcSupport::default())`.
  - Malformed or hostile `_result` command objects (negative or NaN `capsEx`,
    invalid FourCC lengths, duplicate keys where the last value wins).
- Document the breaking enum change (`ClientSessionEvent::ConnectionRequestAccepted`
  unit variant to struct variant) in `kodecs-rtmp/MIGRATE.md` and under
  `kodecs-rtmp/CHANGELOG.md`'s `[Unreleased]` section;
  [kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) holds the `0.2.0`
  publish until all three breaking quests land.

Public API: breaking change on `ClientSessionEvent::ConnectionRequestAccepted`
(adds `caps_ex`, `video_fourccs`, and `audio_fourccs`). Wire: none.

## Closes

- [#41](https://github.com/moq-dev/kodecs/issues/41)

## Related

- [kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) - holds the 0.2.0 publish until all three breaking quests land
- [kodecs-rtmp trim](/quest/m1/kodecs-rtmp-trim.md) - shares the 0.2.0 breaking release
- [kodecs-rtmp caller-supplied time](/quest/m1/kodecs-rtmp-time.md) - shares the 0.2.0 breaking release
