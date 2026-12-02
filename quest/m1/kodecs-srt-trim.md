# [M] kodecs-srt exposes only what a driver uses, with libsrt's defaults

## Goal

kodecs-srt's public API is the listener, caller, and connection state machines,
their settings and statistics, the packet type a driver parses and serializes,
and the stream id access-control syntax; the rest is private. Its defaults are
libsrt's where they differ. Breaking changes ship as one version with a
`MIGRATE.md`.

## Plan

The fork kept srt-protocol's module tree, where every module is public, to keep
the first diff reviewable against upstream.

- Make `protocol`, `packet::control` internals, and `options` validation
  private, keeping what moq-dev/moq's `moq-srt` driver and its tests name.
- Default the sender buffer to libsrt's 8192 packets instead of 32, which
  wedges a sender behind one large keyframe; `moq-srt` overrides it today.
- Name the handshake's MSS field `max_segment_size` on the wire type too,
  matching `ConnInitSettings`.
- Decide whether to keep its `log` diagnostics: no other kodecs crate logs, and moq reads them through `tracing`'s `log` bridge.
- Log a peer's malformed or unsolicited datagrams at debug rather than warn,
  and count them in the statistics instead: a sprayer fills a warn log.
