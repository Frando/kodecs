# kodecs-h264

H.264 bitstream syntax for Rust: NAL units, sequence parameter sets with their
VUI and HRD, picture parameter sets, and slice headers, both parsed and written.

- `Sps::parse` reads one SPS; `Parser` keeps the parameter sets of a stream and
  parses each slice header against them.
- `SpsBuilder`, `PpsBuilder`, and `SliceHeaderBuilder` build what an encoder
  writes, and `write` turns each into an Annex B NAL unit.
- `BitReader` reads the exp-Golomb syntax H.264 and H.265 share.

A bitstream is untrusted input, so malformed syntax returns an `Error` rather
than panicking; the `fuzz/` target checks that, and that everything that parses
writes back out to the same values.

The parser and writer started as
[discord/cros-codecs](https://github.com/discord/cros-codecs), a fork of
ChromiumOS's cros-codecs, and keep its [BSD-3-Clause license](LICENSE).
