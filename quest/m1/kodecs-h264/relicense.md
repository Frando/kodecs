# [L] kodecs-vaapi and moq-dev/moq move to kodecs-h264 0.2

## Goal

kodecs-h264 0.2 is MIT OR Apache-2.0, its public API the clean parsers, writer,
and builders, with the cros-codecs-derived code deleted. Its users move onto it:
kodecs-vaapi's H.264 decoder and encoder, which still depend on the published
0.1, and moq-dev/moq's moq-mux and moq-video (NVENC, VA-API, and OpenH264
paths). They build and pass their tests against 0.2 before moq-dev/moq's bump
PR lands.

## Plan

- kodecs-vaapi's encoder maps directly onto `SpsBuilder`, `PpsBuilder`,
  `SliceHeaderBuilder`, and the writers. Its decoder (`decode.rs`,
  `codec/h264/dpb.rs`, `codec/h264/picture.rs`) uses the derived parser's
  `Slice`, `Field`, `RefPicMarking`, `MaxLongTermFrameIdx`, `Profile`, and
  `Level`, and decodes interlaced streams the 0.2 parser refuses.
- moq-mux reads catalog fields from interlaced SPSs: use `SpsMetadata`. Its MPEG-TS
  timing keeps an `Arc<Parser>` per stream for picture order counts, and its
  Annex B helpers use `BitReader::ebsp` and the lenient `unescape`.
- Check moq-dev/moq with a local `[patch.crates-io]` that never lands
  (kodecs's cross-repository rule). Then bump the version there in its own PR,
  with `cargo clippy` and `cargo nextest` on moq-mux, moq-video (with
  `nvidia`), and the VA-API paths on Linux.

## Waiting

- Maintainer: kodecs-vaapi's H.264 decoder handles interlaced streams through kodecs-h264 0.1's derived parser, which kodecs-h264 0.2 deletes; 0.2 parses only progressive 8-bit 4:2:0 and returns `Unsupported` otherwise. How should kodecs-vaapi move to 0.2?
  - Port it in its own PR and drop interlaced decode (Recommended) - one parser for every path, and the relicense lands now with kodecs-vaapi on the published 0.1 until then
  - Port it in the relicense PR - kodecs-h264 0.2 and kodecs-vaapi move together, but a 4k-line decoder port joins a parser PR and holds it
  - Extend 0.2's parser to field pictures first - keeps interlaced VA-API decode, but takes on field syntax the decoder's scope rules out
