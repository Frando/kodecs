# kodecs-h264

H.264 bitstream syntax for Rust: NAL units, sequence parameter sets with their
VUI and HRD, picture parameter sets, and slice headers, both parsed and written.

- `Sps::parse` takes one SPS NAL unit starting at its header byte. `Parser`
  keeps a stream's parameter sets and parses slice headers against them.
- `SpsBuilder` and `PpsBuilder` build parameter sets whose `write` methods
  append Annex B NAL units. `SliceHeaderBuilder` builds the header, and
  `SliceHeader::write` returns the count of padding bits at the end of the
  header's final byte. Slice data starts at the first of those bits, or at
  the next byte when the count is zero.
- `BitReader` reads the exp-Golomb syntax H.264 and H.265 share.

The parser reports malformed syntax as an `Error`. The
[fuzz target](https://github.com/moq-dev/kodecs/tree/main/kodecs-h264/fuzz)
exercises parsing and checks round trips for SPS, PPS, and the slice header
types the writer supports.

The progressive parser in `syntax` is available alongside these APIs.
[Migration notes](MIGRATE.md) describe its framing, fields, and bit reader.

The crate-root parser and writer started as
[discord/cros-codecs](https://github.com/discord/cros-codecs), a fork of
ChromiumOS's cros-codecs, and keep its [BSD-3-Clause license](LICENSE).
