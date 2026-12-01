# Migrating nvenk

How to update your code for each breaking change, newest first.

## moq-nvenc 0.1 -> nvenk 0.1

`moq-nvenc` 0.1.2 is now `nvenk` 0.1.0. Replace the dependency
(`moq-nvenc = "0.1"` becomes `nvenk = "0.1"`) and the paths (`moq_nvenc::`
becomes `nvenk::`), then:

- Create a `Session` on the thread that uses it: `Buffer`, `Bitstream`, and
  `RegisteredResource` are no longer `Send`.
- Call `Session::register_cuda_resource` in an `unsafe` block, vouching that
  the buffer holds `pitch` bytes per row for the session's height.
- Call `Session::encode_picture` and `Session::end_of_stream` through
  `&mut Session`. On failure, `encode_picture` returns `Rejected`, which hands
  back the input and output buffers.
- Map a registered resource for each encode: `RegisteredResource::map` returns
  the `MappedResource` that `Session::encode_picture` takes.
