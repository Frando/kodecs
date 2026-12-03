# Migrating kodecs-nvenc

How to update your code for each breaking change, newest first.

## kodecs-nvenc 0.1 -> 0.2

The function pointers in `cuvid::Api` return `cuvid::Status`. Convert each
return value with `CUresult::try_from(status)?` before using cudarc's `.result()`
or matching on CUDA status variants. Handle `cuvid::UnknownStatus` as an error.
Its `0` field holds the driver code.

```rust
let status = unsafe { (api.parse_video_data)(parser, &mut packet) };
let result = cudarc::driver::sys::CUresult::try_from(status)?;
result.result()?;
```

## moq-nvenc 0.1 -> kodecs-nvenc 0.1

`moq-nvenc` 0.1.2 is now `kodecs-nvenc` 0.1.0. Replace the dependency
(`moq-nvenc = "0.1"` becomes `kodecs-nvenc = "0.1"`) and the paths (`moq_nvenc::`
becomes `kodecs_nvenc::`), then:

- Create a `Session` on the thread that uses it: `Buffer`, `Bitstream`, and
  `RegisteredResource` are no longer `Send`.
- Call `Session::register_cuda_resource` in an `unsafe` block. Supply the row
  stride in bytes as `pitch`, a multiple of four, and verify that the
  allocation covers all planes of the session's format. Keep writes to the
  allocation outside the lifetime of each mapping.
- Call `Session::encode_picture` and `Session::end_of_stream` through
  `&mut Session`. On failure, `encode_picture` returns `Rejected`, which hands
  back the input and output buffers.
- After synchronizing writes to the input on any non-default CUDA stream, call
  `RegisteredResource::map` for each encode. Pass the returned `MappedResource`
  to `Session::encode_picture`. On success, `Submission::finish` returns the
  bitstream bytes and the input and output handles. Unmap the returned input
  before writing to the allocation again.
