# [L] kodecs-vaapi and moq-dev/moq move to kodecs-h264 0.2

## Goal

kodecs-h264 0.2 is MIT OR Apache-2.0, its public API the clean parsers, writer,
and builders, with the cros-codecs-derived code deleted. Its users move onto it:
kodecs-vaapi's H.264 decoder and encoder, which still depend on the published
0.1, and moq-dev/moq's moq-mux and moq-video (NVENC, VA-API, and OpenH264
paths). They build and pass their tests against 0.2 before moq-dev/moq's bump
PR lands.

## Plan

- kodecs-vaapi moves to 0.2 in its own PR, which drops interlaced decode
  (maintainer decision,
  https://github.com/moq-dev/kodecs/pull/90#issuecomment-7369654057; rejected:
  porting it in the relicense PR, teaching 0.2's parser field pictures). Until
  then it stays on the published 0.1.
- kodecs-vaapi's encoder maps directly onto `SpsBuilder`, `PpsBuilder`,
  `SliceHeaderBuilder`, and the writers. Its decoder (`decode.rs`,
  `codec/h264/dpb.rs`, `codec/h264/picture.rs`) uses the derived parser's
  `Slice`, `Field`, `RefPicMarking`, and `MaxLongTermFrameIdx`, which 0.2
  replaces or drops, and decodes interlaced streams the 0.2 parser refuses.
  `NaluType`, `Profile`, and `Level` stay enums in 0.2.
- moq-mux reads catalog fields from interlaced SPSs: use `SpsMetadata`. Its MPEG-TS
  timing keeps an `Arc<Parser>` per stream for picture order counts, and its
  Annex B helpers use `BitReader::ebsp` and the lenient `unescape`.
- Check moq-dev/moq with a local `[patch.crates-io]` that never lands
  (kodecs's cross-repository rule). Then bump the version there in its own PR,
  with `cargo clippy` and `cargo nextest` on moq-mux, moq-video (with
  `nvidia`), and the VA-API paths on Linux.

