# kodecs

Media crates for Rust that are useful without [MoQ](https://github.com/moq-dev/moq), each published to crates.io under its own name and version line.
They move in from moq-dev/moq one at a time.

- [`kodecs-h264`](kodecs-h264): H.264 bitstream parsing and writing
- `kodecs-h265`: H.265 bitstream parsing
- `kodecs-opus`: Opus
- `kodecs-vaapi`: VA-API
- [`kodecs-nvenc`](kodecs-nvenc): NVENC and NVDEC, loaded from the NVIDIA driver at runtime
- `kodecs-v4l`: Video4Linux
- [`kodecs-rtmp`](kodecs-rtmp): RTMP handshake, chunk codec, AMF0, and session state machines

## Development

Run inside the Nix dev shell so local tooling matches the merge queue:

```bash
nix develop --command just check  # lint, format, and compile checks
nix develop --command just test   # tests
nix develop --command just fix    # fix what the checks can
```

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT) at your option, except `kodecs-rtmp`, a fork of MIT-only code, which is MIT ([kodecs-rtmp/LICENSE](kodecs-rtmp/LICENSE)).
