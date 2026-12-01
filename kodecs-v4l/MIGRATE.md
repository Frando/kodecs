# Migrating kodecs-v4l

How to update your code for each breaking change, newest first.

## kodecs-v4l 0.1 -> 0.2

`Format` converts from `v4l2_pix_format` with `TryFrom` instead of `From`, and fails with `io::ErrorKind::InvalidData` on a field order, colorspace, quantization, or transfer function code the crate doesn't know, where it used to panic.
Replace `Format::from(pix)` or `pix.into()` with `Format::try_from(pix)?`.

## moq-v4l 0.1 -> kodecs-v4l 0.1

`moq-v4l` is now `kodecs-v4l`, published from [moq-dev/kodecs](https://github.com/moq-dev/kodecs).
Replace `moq-v4l = "0.1"` with `kodecs-v4l = "0.1"` in `Cargo.toml` and `moq_v4l::` with `kodecs_v4l::` in code.

Changes since `moq-v4l` 0.1.0:

- `v4l2::open` returns an `OwnedFd` that closes the device when dropped; drop it instead of calling the removed `v4l2::close`.
- `io::mmap::Stream` has no lifetime parameter; write `Stream` for `Stream<'static>`.
- `control`, `Control`, `Device::{query_controls, control, set_control, set_controls}`, and the empty `v4l2::videodev` module are removed ([moq-dev/moq#7459](https://github.com/moq-dev/moq/pull/7459)); set controls through the raw `v4l2` ioctl layer.
- `buffer::Type::VbiCaputre` is spelled `VbiCapture` (still value 4).
