# [S] kodecs-v4l never panics on driver input and keeps a start failure's cause

## Goal

No value a V4L2 driver or `/dev` returns panics kodecs-v4l, a failed stream
start reports its own error rather than the rollback's, and capture retry
after a timeout has a vivid test on both stream kinds.

## Plan

Found by the review of [moq-dev/kodecs#11](https://github.com/moq-dev/kodecs/pull/11),
which moved the crate in unchanged; all of it predates the move.

- `From<v4l2_pix_format>` (`src/format/mod.rs`) `.expect`s its field,
  colorspace, quantization, and transfer conversions, so `Capture::format()`
  panics on a code the enums don't list (colorspace 4, BT878, or one a newer
  kernel adds). Make it `TryFrom` returning `io::Error`, or map unknown
  values to a variant that carries the raw code.
- `Capabilities::from` (`src/capability.rs`) and `Description::from`
  (`src/format/description.rs`) unwrap `str::from_utf8` on driver strings,
  and `Node::index` (`src/context.rs`) unwraps a digit parse of any `/dev`
  name starting with `video`, so `enum_devices()` panics on `video-foo`. Use
  `from_utf8_lossy`, and skip names without an index.
- `start` in `src/io/mmap/stream.rs` and `src/io/userptr/stream.rs` rolls back
  with `self.stop()?`, so a failing STREAMOFF replaces the original error.
  Return the original error whatever the rollback returns.
- Add vivid tests for mmap and userptr capture that loop `next` with a 1 ms
  timeout past `TimedOut`, as `output_retries_a_timed_out_dequeue` does for
  output; userptr has no vivid test yet.

Public API: the `TryFrom` change is breaking; record it in `MIGRATE.md`.
