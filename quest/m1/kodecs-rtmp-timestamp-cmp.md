# [XS] Give wrapping RTMP timestamps an explicit adjacent comparison

## Goal

`RtmpTimestamp` no longer implements the non-transitive `Ord`, `PartialOrd`,
and mixed `u32` `PartialOrd` traits, and instead exposes an explicit
`cmp_adjacent(&self, other: Self) -> Option<Ordering>` method that returns
`None` at the exact half-cycle (`0x8000_0000`). Wrapping `+`/`-`, `Eq`/
`PartialEq`, and the wire representation stay unchanged. Ships in `kodecs-rtmp`
0.2.0.

## Plan

Decided 2026-12-02 (maintainer, /quest-import): ✅ remove `Ord`, `PartialOrd`,
and mixed `u32` `PartialOrd` from `RtmpTimestamp` and add
`cmp_adjacent(&self, other: Self) -> Option<Ordering>` (rejected: removing
ordering with no replacement method; keeping the non-transitive `Ord` impl).

- Origin: inherited from `rml_rtmp`
  ([moq-dev/kodecs#13](https://github.com/moq-dev/kodecs/pull/13)) and surfaced
  by the invariants audit
  ([moq-dev/kodecs#61](https://github.com/moq-dev/kodecs/pull/61)).
- In `kodecs-rtmp/src/time.rs`, remove `impl Ord for RtmpTimestamp`,
  `impl PartialOrd for RtmpTimestamp`, `impl PartialOrd<u32> for RtmpTimestamp`,
  and `impl PartialOrd<RtmpTimestamp> for u32`.
- Add `RtmpTimestamp::cmp_adjacent(&self, other: Self) -> Option<Ordering>`
  using RTMP's 2^31 - 1 adjacency window, returning `None` when the distance is
  exactly `0x8000_0000` (ambiguous half-cycle).
- Update `time.rs` rustdocs and unit tests to cover equal values, wraparound in
  both directions, and the `0x8000_0000` half-range boundary.
- Check downstream callers in `moq-dev/moq` with a local `[patch.crates-io]`
  that never lands, and document the breaking change in `kodecs-rtmp/MIGRATE.md`
  and `kodecs-rtmp/CHANGELOG.md` (`[Unreleased]`).

## Closes

- [#64](https://github.com/moq-dev/kodecs/issues/64)

## Related

- [kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) - ships the breaking RTMP changes together
