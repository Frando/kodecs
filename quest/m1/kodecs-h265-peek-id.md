# [XS] Let kodecs-h265 callers read the parameter set id a refused SPS or PPS dropped

## Goal

`kodecs_h265::Sps::peek_id` is public and a matching public `Pps::peek_id`
exists. Each reads the parameter set id from `Nalu::payload()`. For a NAL unit
of the matching type in the base layer (`nuh_layer_id == 0`), a failed
`Parser::parse_sps` or `Parser::parse_pps` clears the set at that id if
`peek_id` succeeds. If the id cannot be read, or the parser rejects the type
or layer, no set is cleared. A caller such as moq-mux's MPEG-TS timing can use
those conditions to determine which cached set it needs to invalidate.
Additive; no existing API changes.

## Plan

Decided 2026-12-02 (maintainer, /quest-import): ✅ make `Sps::peek_id` public
and add `Pps::peek_id` (rejected: returning the dropped id inside a new error
type from `parse_sps`/`parse_pps`, which breaks the just-published 0.1 error
type; closing the issue).

- `kodecs-h265/src/sps.rs`: make `Sps::peek_id` `pub` with rustdoc tying it
  to `Parser::parse_sps`'s drop.
- Add `Pps::peek_id(payload: &[u8]) -> Result<u8>` (the `read_ue_max(63)` that
  `Parser::parse_pps` does on failure) and have `parse_pps` call it, so the
  parser and callers share one function and cannot disagree.
- Update `Parser::parse_sps`/`parse_pps` rustdoc to point at `peek_id` and
  describe the type and layer checks that precede eviction.
- Unit tests: a refused base-layer SPS and PPS of the matching type whose id
  reads report that id and leave its set absent from the parser. A unit too
  short to read an id returns `Err` and leaves every set in place.
- `kodecs-h265/CHANGELOG.md` `[Unreleased]`: note the additions.
- Origin: requested for moq-mux's MPEG-TS timing
  ([moq-dev/moq#10179](https://github.com/moq-dev/moq/pull/10179)), which
  today drops the whole access unit's clock on any refused SPS.

Public API: adds `Sps::peek_id` (now public) and `Pps::peek_id`. Wire: none.

## Closes

- [#71](https://github.com/moq-dev/kodecs/issues/71)
