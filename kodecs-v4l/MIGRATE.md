# Migrating kodecs-v4l

How to update your code for each breaking change, newest first.

## moq-v4l 0.1 -> kodecs-v4l 0.1

`moq-v4l` is now `kodecs-v4l`, published from [moq-dev/kodecs](https://github.com/moq-dev/kodecs).
Replace `moq-v4l = "0.1"` with `kodecs-v4l = "0.1"` in `Cargo.toml` and `moq_v4l::` with `kodecs_v4l::` in code.

Changes since `moq-v4l` 0.1.0:

- `v4l2::open` returns an `OwnedFd` that closes the device when dropped; drop it instead of calling the removed `v4l2::close`.
- `io::mmap::Stream` has no lifetime parameter; write `Stream` for `Stream<'static>`.
