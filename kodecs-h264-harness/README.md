# kodecs-h264-harness

Checks H.264 decoders bit for bit against the ITU-T H.264.1 conformance streams, for
kodecs-h264. Unpublished.

- [`conformance.txt`](conformance.txt) lists every conformance stream in kodecs-h264's scope
  (Baseline, Main, and High; progressive, 8-bit, 4:2:0, one slice group) with its sha256.
  `flake.nix` fetches each archive into the Nix store, so a host fetches them from the ITU
  once (1.6 GB) and its store, or a binary cache holding them, serves them after. `just test`,
  `just reference`, and `just bench -- -p kodecs-h264-reference` point
  `$KODECS_H264_CONFORMANCE` at them; a bare `cargo test` fails without it.
- `conformance::Archive::check` decodes a stream through any `Decoder` and fails on the first
  picture that differs from the stream's reference output, or on a wrong picture count.
- `tests/conformance.rs`, part of `just test`, needs no decoder: kodecs-h264's parser splits
  every stream into access units and sizes each picture by its SPS's cropping, and the
  reference output must hold exactly those pictures. It also checks that the comparison
  catches a changed sample and a missing picture.

Every decoder sits behind the `Decoder` trait, fed one access unit at a time, split from the
stream by `access_units` as 7.4.1.2.3 and 7.4.1.2.4 say.

OpenH264 and FFmpeg, the reference decoders, live in
[`kodecs-h264-reference`](../kodecs-h264-reference), outside the merge queue's build.
