# [XS] Let kodecs-h265 callers read the parameter set id a refused SPS or PPS dropped

## Goal

`kodecs_h265::Sps::peek_id` is public and a matching public `Pps::peek_id`
exists, each documented as returning the id whose active set
`Parser::parse_sps` / `Parser::parse_pps` dropped when they refused the unit
(and `Err` when no id was read, so no set was dropped). A caller such as
moq-mux's MPEG-TS timing can then tell "this id is now missing" apart from
"the parser state is unknown". Additive; no existing API changes.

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
- Update `Parser::parse_sps`/`parse_pps` rustdoc to point at `peek_id`.
- Unit tests: a refused SPS and PPS whose id reads report that id and leave
  its set absent from the parser; a unit too short to read an id returns `Err`
  and leaves every set in place.
- `kodecs-h265/CHANGELOG.md` `[Unreleased]`: note the additions.
- Origin: requested for moq-mux's MPEG-TS timing
  ([moq-dev/moq#10179](https://github.com/moq-dev/moq/pull/10179)), which
  today drops the whole access unit's clock on any refused SPS.

Public API: adds `Sps::peek_id` (now public) and `Pps::peek_id`. Wire: none.

## Closes

- [#71](https://github.com/moq-dev/kodecs/issues/71)
