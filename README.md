# kodecs

Media crates for Rust that are useful without [MoQ](https://github.com/moq-dev/moq), each published to crates.io under its own name and version line.
They move in from moq-dev/moq one at a time.

- [`k264`](k264): H.264 bitstream parsing and writing
- `k265`: H.265 bitstream parsing
- [`kodecs-opus`](kodecs-opus): Opus, through libopus transpiled to Rust
- `kaapi`: VA-API
- [`nvenk`](nvenk): NVENC and NVDEC, loaded from the NVIDIA driver at runtime
- `k4l`: Video4Linux
- `ktmp`: RTMP

## Development

Run inside the Nix dev shell so local tooling matches the merge queue:

```bash
nix develop --command just check  # lint, format, and compile checks
nix develop --command just test   # tests
nix develop --command just fix    # fix what the checks can
```

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT) at your option, except where a crate's own `license` field and `LICENSE` file say otherwise, which govern it: `k264` and `kodecs-opus` are BSD-3-Clause, and `nvenk` is MIT.
