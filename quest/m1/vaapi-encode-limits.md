# [S] kodecs-vaapi reports and enforces the encoder's surface size limits

## Goal

kodecs-vaapi reads the minimum and maximum surface width and height of a
codec's encode config from libva. A bound the driver omits is unknown, not
zero. `encode::probe` returns those limits, so a caller such as moq-video's
`Kind::Auto` can pass over a render node that cannot encode its frame size.
`Encoder::new` rejects a frame outside the limits with an error that names the
limit, where today it fails with an opaque driver error (AMD VCN 5 radeonsi
encodes no H.265 narrower than 384). Non-goals: per-driver tables, a
hard-coded 384, and NVENC or VideoToolbox.

## Plan

Decided 2026-12-02 (maintainer, /quest-import):

- ✅ Plan [#93](https://github.com/moq-dev/kodecs/issues/93) (rejected: close, leave open).
- ✅ Check both minimum and maximum, which come from the same
  `vaQuerySurfaceAttributes` call (rejected: minimum only, which leaves an
  oversized frame to the driver error).
- ✅ `probe(display, codec) -> anyhow::Result<Limits>`, which callers compare
  against themselves (rejected: `probe` taking the frame size and failing,
  which needs less public API).

Guidance:

- Create the encode `VaConfig` for the codec's profile and entrypoint, as
  `Encoder::new` does, and query `VASurfaceAttribMinWidth`, `MinHeight`,
  `MaxWidth`, and `MaxHeight` the way `alignment()` in
  `kodecs-vaapi/src/encode/h265.rs` queries `VASurfaceAttribAlignmentSize`.
  Do it for H.264 and H.265 alike in `encode.rs`, not only `h265.rs`.
- `Limits` keeps each bound per axis as an `Option`. Give it one method that
  checks a frame size and errors naming the bound it breaks, so `Encoder::new`
  and callers share the comparison. Callers pass the frame size. The check
  compares whatever size the driver enforces the bound on. For H.264,
  `Encoder::new` creates the context at the frame size. For H.265 it uses
  `Stream::coded()`, the frame rounded up to minimum coding blocks and the
  surface alignment (64 wide on radeonsi). So `probe` records the rounding,
  and a 360-wide H.265 frame coded 384 wide is not rejected unless hardware
  shows the driver also bounds the 360-wide input surface. The AMD hardware
  test settles which: try a frame just under the minimum that rounds up to it.
- `Encoder::new` runs that check. Its device auto-pick (`open_first`) skips a
  node whose limits exclude the frame. A named device is still never swapped,
  and fails with the named limit.
- A unit test covers the comparison, with bounds present and absent. Run an
  ignored hardware test on an AMD render node: `probe` reports a minimum
  width of 384 for H.265, and a 320-wide H.265 encode fails naming it. Record
  in the PR what iHD reports. If radeonsi omits the bound, stop and ask the
  maintainer whether to drop the quest or reopen the rejected per-driver
  table, since a missing bound leaves the opaque error in place.
- `kodecs-vaapi/CHANGELOG.md` `[Unreleased]`: note the breaking `probe`
  return type and the new size check.
- Once released, moq-dev/moq's `quest/m3/h265-min-width.md` bumps to this
  version.

Public API: breaking. `encode::probe` returns `Limits` instead of `()`, and
`Limits` is new. Wire: none.

## Hosts

- linux - VA-API

## Closes

- [#93](https://github.com/moq-dev/kodecs/issues/93)
