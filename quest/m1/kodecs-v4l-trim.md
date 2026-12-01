# [M] kodecs-v4l keeps only the V4L2 surface its users stream through

## Goal

kodecs-v4l's public API holds what moq-dev/moq's capture and mem-to-mem paths
use, plus what those paths plausibly need next; the rest is deleted, not
hardened, and the remaining enumeration helpers report driver errors instead
of truncating. Breaking changes ship as one version with a `MIGRATE.md` entry.

## Plan

Decided 2026-12-01 (maintainer, /quest-run): ✅ delete all of it: userptr, `Output`/`OutputStream`, frame size and interval enumeration, and `Format`'s colour enums (rejected: userptr and `Output` only; keep the API and fix it).

Found by the code audit ([moq-dev/kodecs#23](https://github.com/moq-dev/kodecs/pull/23)) (2026-11-30). moq-dev/moq's
`main` still uses its in-tree `moq-v4l`, whose API matches; it uses `Device`
(`new`, `with_path`, `query_caps`, `handle`), `Capabilities`, `context`,
`Capture::{set_format, set_params, params}` (`enum_formats` in one test),
`Format`'s size and fourcc, `FrameSizeEnum`/`FrameIntervalEnum` built from raw
structs, `io::mmap::Stream` capture, and the raw `v4l2` and `sys` layers.
The vendor sync's lesson applies: deleting an API with no consumer beats
porting fixes to it.

Unused by any consumer:

- `io::userptr` and `prelude::UserptrStream` (about 330 lines, 95% a copy of
  mmap's capture stream).
- `video::Output`, `video/output/`, `OutputStream` and its mmap impl, and their
  two vivid tests (about 260 lines); moq's mem-to-mem codecs drive `sys` and
  `vidioc` directly. With `Output` gone, `video/macros.rs` becomes plain methods.
- `Capture::{enum_framesizes, enum_frameintervals}`, `FrameSize`,
  `FrameInterval`, and their macros; moq rewrote all three enumerations with
  raw ioctls because the crate's treat any error after the first entry as end
  of list and skip entries that fail `TryFrom`. `enum_formats` also returns
  `Ok(vec![])` for an error on the first call.
- `FrameSizeEnum::to_discrete` (panics on a driver step of 0), `impl
  io::Read`/`io::Write` for `Device`, `Timestamp::new` and its `Duration` and
  `timeval` conversions (wrapping negatives), `Parameters::with_fps`,
  `Stream::{new, handle, clear_timeout}`, `FourCC::str`,
  `Memory::{Overlay, DmaBuf}`, `buffer::Type::Private`, the `prelude` module;
  `Node::new` becomes `pub(crate)`.
- `Format`'s `field_order`, `colorspace`, `quantization`, `transfer`, and
  `flags`, with their four enum modules (about 240 lines). moq reads only size,
  stride, and fourcc. v4l-hardening
  ([moq-dev/kodecs#21](https://github.com/moq-dev/kodecs/pull/21)) made
  `Format`'s conversion from `v4l2_pix_format` a `TryFrom` only because of
  these enums; with them gone it is infallible again, so return it to `From`
  and rewrite #21's `kodecs-v4l 0.1 -> 0.2` `MIGRATE.md` entry to describe the
  removed fields instead, if 0.2 is still unpublished.

Private, landing with it:

- The `Metadata` construction (three copies) and poll-then-dequeue logic shared
  between mmap capture and output.
- `set_format` re-reads the format with `G_FMT` though `S_FMT` writes it back.
- Stale docs: `io/*/stream.rs` says a timeout needs a non-zero value
  (`Duration::ZERO` times out at once), `Node::new` says it opens the device,
  and `lib.rs` lists a DMA backend that doesn't exist and its example takes
  `&mut dev` for a `&Device` parameter.

Also delete what v4l-hardening
([moq-dev/kodecs#21](https://github.com/moq-dev/kodecs/pull/21)) added to the
deleted code: userptr's start-failure handling and its two vivid tests in
`io/userptr/stream.rs`, `unknown_codes_are_errors`
in `format/mod.rs`, and the `format::Flags` line of
`kernel_flags_survive_conversion` in `lib.rs`. Keep `io::vivid_node`, which the
mmap capture tests use. #21 already fixed the two `enum_devices` unwraps
(`context.rs`) the code audit had found; nothing remains here for them.
