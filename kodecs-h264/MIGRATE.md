# Previewing the progressive parser

The crate root still exposes the derived parser, writer, and builders. To
exercise the progressive parser alongside them, import `kodecs_h264::syntax`.

- Construct `Parser::new(max_bytes)` with the application's maximum raw NAL
  size. Pass a length-delimited NAL starting at its header to `parser.parse`,
  or an Annex B stream to `parser.next(&mut remaining)`. Both count transport
  padding. After receiving an SPS, framing uses the largest NAL CPB size of
  the stored SPSs, capped by the application ceiling. Each PPS and slice
  also pays its complete transport length against the SPS it references.
- To frame without decoding, use `Nalu::next(&mut remaining, max_bytes)`.
  Leading bytes and trailing zeros count. The three-byte start code is free.
  A budget error discards the remaining Annex B input without searching it.
- For a standalone SPS use `Sps::parse(nal, max_bytes)`. For catalog and
  timing information use `SpsMetadata::parse(nal, max_bytes)`. Its width and
  height are cropped luma samples, including both fields for interlaced video.
  Its `vui` distinguishes a parsed VUI, an absent VUI, and an invalid VUI.
- Match `Unit::Sps(id)`, `Unit::Pps(id)`, or `Unit::Slice(header)` on the
  stream parser's result. Look up a stored parameter set with `sps(id)` or
  `pps(id)`. An updated SPS reparses the PPSs that refer to it.
- SPS dimensions are in macroblocks (`width_mbs` and `height_mbs`).
  Multiply by 16 for coded luma samples. The four optional crop offsets are
  already in luma samples. VUI and HRD fields use `Option` for presence.
- SPS, PPS and slice headers give reference counts, logarithms, and QP as
  decoded values. For example, subtract 26 from `Pps::pic_init_qp` when
  populating a hardware field named `pic_init_qp_minus26`.
  `header_bit_size` includes the one-byte NAL header and excludes emulation
  prevention bytes. The syntax header exposes the VA-API offset. The legacy
  header also reports separate POC and reference-marking bit sizes and an
  emulation-prevention byte count. Consumers that need those fields can use
  the crate-root parser during the preview.
- `Pps::ids` and `SliceHeader::pps_id` read an unescaped RBSP without the
  one-byte NAL header. Read length-delimited SEI message fields with
  `BitReader::new`. Its `more_data()` includes every supplied bit.
- `BitReader::new` takes an unescaped, length-delimited payload and returns
  a result. For escaped input call `unescape(payload, max_bytes)` first. Fixed-width and unsigned
  Exp-Golomb reads return `u32`, and signed reads return `i32`. Use a checked
  conversion when the consumer needs a narrower type.
