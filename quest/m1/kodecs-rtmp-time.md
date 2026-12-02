# [S] kodecs-rtmp takes caller-supplied elapsed time instead of reading kio's clock

## Goal

`kodecs-rtmp` drops its `kio` dependency (normal and dev) and takes
caller-supplied `elapsed: std::time::Duration` wherever `ClientSession` and
`ServerSession` originate messages, keeping `clippy.toml`'s ban on
`std::time::Instant::now` and preserving wire behaviour, so `kodecs-rtmp` is
sans-io and `moq-dev/moq` can drop `[patch.crates-io] kio`.

Non-goals: changing wire behaviour, changing `kodecs-srt` (open PR
[moq-dev/kodecs#49](https://github.com/moq-dev/kodecs/pull/49)), or updating
`moq-rtmp` (tracked in `moq-dev/moq`'s
[no-cargo-patch](https://github.com/moq-dev/moq/blob/main/quest/m3/no-cargo-patch.md)).

## Plan

Decided 2026-12-01 (maintainer, /quest-import of
[#47](https://github.com/moq-dev/kodecs/issues/47)): ✅ pass
`elapsed: std::time::Duration` to each session method that originates messages
(rejected: passing `RtmpTimestamp` directly, which pushes the
`as_millis() as u32` wrap onto every caller; adding a stateful `set_time`
setter, which lets callers silently forget to advance time).

Guidance:

- Remove `kio` from `kodecs-rtmp/Cargo.toml` (`[dependencies]` and
  `[dev-dependencies]`), and delete `start_time: Instant` and `get_epoch` from
  `ClientSession` (`sessions/client/mod.rs`) and `ServerSession`
  (`sessions/server/mod.rs`).
- Define and document the `elapsed` contract in every method's rustdoc and in
  `kodecs-rtmp/MIGRATE.md`: `elapsed` is monotonic time since the session was
  created (starting at `Duration::ZERO`, matching `ServerSession::new`'s initial
  stamps) and must not decrease between calls, because `chunk_io/serializer.rs`
  computes wrapping timestamp deltas from the previous header timestamp.
- Convert `elapsed: Duration` via `RtmpTimestamp::new(elapsed.as_millis() as u32)`
  in one shared helper so the modulo-2^32 ms wrap stays in one place.
- Methods taking `elapsed: Duration`:
  - `ClientSession`: `handle_input`, `request_connection`, `request_playback`,
    `request_publishing`, `stop_playback`, `stop_publishing`,
    `send_ping_request`, and `publish_metadata`. (`publish_video_data`,
    `publish_audio_data`, and `publish_data` already take `RtmpTimestamp`, and
    `ClientSession::new` originates no stamped messages.)
  - `ServerSession`: `handle_input`, `accept_request`, `reject_request`,
    `send_metadata`, `send_ping_request`, and `finish_playing`.
    (`ServerSession::new` stamps its initial setup packets at
    `RtmpTimestamp::new(0)`, matching `Duration::ZERO` at creation;
    `send_video_data` and `send_audio_data` already take `RtmpTimestamp`.)
- Keep every existing ban in `kodecs-rtmp/clippy.toml` (`std::time::Instant::now`,
  `std::time::Instant::elapsed`, `std::time::SystemTime::now`,
  `std::time::SystemTime::elapsed`, `std::thread::sleep`,
  `std::time::SystemTime`, and `std::time::Instant`), updating only the reason
  messages from `kio::clock` to caller-supplied `Duration`.
- Update `kodecs-rtmp/src/lib.rs` crate docs and convert the `#[kio::test]`
  monotonic/wrap tests in `sessions/client/mod.rs` and `sessions/server/mod.rs`
  to plain `#[test]` tests passing `Duration::from_millis(...)` (including the
  `1 << 32` ms wrap).
- Document the breaking signatures and `kio` removal in `kodecs-rtmp/MIGRATE.md`
  and under `kodecs-rtmp/CHANGELOG.md`'s `[Unreleased]` section;
  [kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) holds the `0.2.0`
  publish until all three breaking quests land.

Public API: breaking change on `ClientSession` and `ServerSession` methods that
originate messages (adds `elapsed: std::time::Duration`), and drops `kio` from
dependencies. Wire: none.

## Closes

- [#47](https://github.com/moq-dev/kodecs/issues/47)

## Related

- [kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) - holds the 0.2.0 publish until all three breaking quests land
- [kodecs-rtmp trim](/quest/m1/kodecs-rtmp-trim.md) - shares the 0.2.0 breaking release and session connection plumbing
- [kodecs-rtmp client capabilities](/quest/m1/kodecs-rtmp-client-caps.md) - shares the 0.2.0 breaking release
