# Fuzzing kodecs-h264

`stream` checks that the derived parser and writer round-trip an Annex B stream.
`differential` compares the same NAL units through the progressive parser and the
derived parser. Both targets start with the checked-in streams in `tests/data`.
The differential run also reads the stream corpus when one is available.
Keep fixed inputs under `fuzz/regressions/<target>/` for replay in `just test`.

```bash
nix develop --command just fuzz stream -- -max_total_time=300
nix develop --command just fuzz differential -- -max_total_time=300
nix develop --command cargo run -p kodecs-h264 --example differential -- -v FILE
```

## Differences found

Before the move into kodecs-h264, the spike target ran clean for 45 minutes (3.7 million inputs) after
these were settled, 10 more (0.8 million) after the review fixes, and 10
more (0.7 million) after CodeRabbit's. Each difference was a bug in the new parsers, fixed, or
one of the kinds below, which `tests/common/mod.rs` recognizes and skips.

Bugs in the new parsers, fixed:

- The forbidden three-byte sequences of 7.4.1 (`0x000000`-`0x000002`, and
  `0x000003` followed by a byte over 3) accepted.
- A slice header that ends at the stop bit, with no slice data, accepted.
- Memory management operations 4, 5, and 6 accepted more than once in one
  slice header (7.4.3.3).
- Trailing zero bytes accepted after an SPS's or PPS's stop bit; only slices
  may carry `cabac_zero_word`s.
- A PPS's absent scaling lists fell back to its SPS's (rule B) when the SPS
  had none, where they take rule A's defaults (Table 7-2).
- Found in review rather than by fuzzing: an IDR slice with a nonzero
  `frame_num` or `nal_ref_idc` 0 accepted (7.4.1, 7.4.3). The old parser
  accepts both.
- Found in review (CodeRabbit) rather than by fuzzing, each accepted by the
  old parser too: a NAL unit ending in a zero byte (7.4.1); memory management
  operation 5 beside operations 1 to 3, or after 6 (7.4.3.3); NAL and VCL
  HRDs giving different SEI field widths, and low delay with more than one CPB
  (E.2.2). Frame dimensions over every level's limit now return `Level`, not
  `Range`, so the target recognizes them as level overruns.
- In the target itself, found in review: an empty NAL unit between two start
  codes ended the comparison early, so the target passed whatever followed it
  unread.

Spec violations the old parser accepts:

- `forbidden_zero_bit` set or an SPS/PPS with zero `nal_ref_idc` (7.4.1).
- VUI motion-vector length exponents above 15 (E.2.1).
- The derived escape helper omits the final emulation-prevention byte after a
  CABAC zero word. Annex B would strip the unprotected zeros (7.4.1).
- Bytes after an end-of-sequence or end-of-stream header (7.3.2.5-6).
- Forbidden three-byte sequences after the syntax it reads.
- `abs_diff_pic_num_minus1` reaching `MaxPicNum`.
- A `level_idc` outside Table A-1 or a level 1b encoding invalid for the profile.
- A slice header that runs into the stop bit.

Scope, where the new parsers return `Unsupported` and the old ones parse:
interlaced, non-4:2:0, and high-bit-depth SPSs; data partitioning; SP and SI
slices. Level overruns (frame size, DPB size, reference counts) are rejected
by design. Both reject slice groups (FMO).
