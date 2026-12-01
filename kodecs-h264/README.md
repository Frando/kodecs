# kodecs-h264

H.264 bitstream syntax for Rust: NAL units, sequence parameter sets with their
VUI and HRD, picture parameter sets, and slice headers, both parsed and written.

- `Sps::parse` takes one SPS NAL unit starting at its header byte. `Parser`
  keeps a stream's parameter sets and parses slice headers against them.
- `SpsBuilder` and `PpsBuilder` build parameter sets whose `write` methods
  append Annex B NAL units. `SliceHeaderBuilder` builds the header, and
  `SliceHeader::write` leaves the slice data for the encoder to append.
- `BitReader` reads the exp-Golomb syntax H.264 and H.265 share.

The parser reports malformed syntax as an `Error`. The [fuzz target](fuzz/)
exercises parsing and checks round trips for SPS, PPS, and the slice header
types the writer supports.

The parser and writer started as
[discord/cros-codecs](https://github.com/discord/cros-codecs), a fork of
ChromiumOS's cros-codecs, and keep its [BSD-3-Clause license](LICENSE).
