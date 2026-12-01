# kodecs

Media crates for Rust that are useful without [MoQ](https://github.com/moq-dev/moq), each published to crates.io under its own name and version line.
They move in from moq-dev/moq one at a time.

- [`kodecs-h264`](kodecs-h264): H.264 bitstream parsing and writing
- `kodecs-h265`: H.265 bitstream parsing
- [`kodecs-opus`](kodecs-opus): Opus, through libopus transpiled to Rust, checked against C libopus by the unpublished [`kodecs-opus-harness`](kodecs-opus-harness)
- `kodecs-vaapi`: VA-API
- [`kodecs-nvenc`](kodecs-nvenc): NVENC and NVDEC, loaded from the NVIDIA driver at runtime
- [`kodecs-v4l`](kodecs-v4l): Video4Linux 2
- [`kodecs-rtmp`](kodecs-rtmp): RTMP handshake, chunk codec, AMF0, and session state machines

## Development

Run inside the Nix dev shell so local tooling matches the merge queue:

```bash
nix develop --command just check  # lint, format, and compile checks
nix develop --command just test   # tests
nix develop --command just fix    # fix what the checks can
nix develop --command just v4l2   # kodecs-v4l's tests against the vivid virtual camera
```

`just v4l2` needs Linux with the `vivid` module loaded (`sudo modprobe vivid`) and read-write access to its `/dev/video*` nodes; without them the tests fail.

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT) at your option, except where a crate's own `license` field and `LICENSE` file say otherwise, which govern it: `kodecs-h264` and `kodecs-opus` are BSD-3-Clause, and `kodecs-nvenc`, `kodecs-v4l`, and `kodecs-rtmp` are MIT.
