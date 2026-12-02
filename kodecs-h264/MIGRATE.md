# Previewing the progressive parser

The crate root still exposes the derived parser, writer, and builders. To
exercise the progressive parser alongside them, import `kodecs_h264::syntax`.

- Pass a complete NAL unit, starting at its header byte, to `Sps::parse`
  or `Parser::parse`. Both accept trailing transport padding. For an Annex B
  stream, `Nalu::next(&mut remaining)` advances a borrowed slice and returns
  the header and escaped payload.
- Match `Unit::Sps(id)`, `Unit::Pps(id)`, or `Unit::Slice(header)` on the
  stream parser's result. Look up a stored parameter set with `sps(id)` or
  `pps(id)`. An updated SPS reparses the PPSs that refer to it.
- SPS dimensions are in macroblocks (`width_mbs` and `height_mbs`).
  Multiply by 16 for coded luma samples. The four optional crop offsets are
  already in luma samples. VUI and HRD fields use `Option` for presence.
- Slice headers give reference counts, logarithms, and QP as decoded values.
  `header_bit_size` includes the one-byte NAL header and excludes emulation
  prevention bytes.
- `BitReader::new` takes an unescaped, length-delimited payload and returns
  a result. For escaped input call `unescape` first. Fixed-width and unsigned
  Exp-Golomb reads return `u32`, and signed reads return `i32`. Use a checked
  conversion when the consumer needs a narrower type.
