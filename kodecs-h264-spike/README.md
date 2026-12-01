# kodecs-h264-spike

A throwaway spike, never published, testing whether kodecs-h264's planned
proofs and kernels are practical. Its verdict is in the
[decoder epic's](/quest/m1/kodecs-h264/decoder/README.md) Plan, and
[parsers](/quest/m1/kodecs-h264/parsers.md) carries what survives into
kodecs-h264.

- `bits`, `sps`, `pps`, `scaling`, `slice`, `parser`: a bit reader and SPS (with
  VUI and HRD), PPS, and slice-header parsers, written for proof. Verus proves
  they never panic or overflow, and that every buffer an accepted SPS implies
  (frame, DPB, reference counts) fits the level's Table A-1 limits; streams
  over them are rejected.
- `mc`: luma 6-tap motion compensation (8.4.2.2.1) as scalar Rust, AVX2
  intrinsics, and AVX2 `global_asm!`, chosen at startup. Each kernel's memory
  footprint is a written contract (`mc::contract`), and Verus proves
  `mc::predict` meets it for every motion vector, including ones far outside
  the picture.
- `fuzz`: the differential check of the new parsers against kodecs-h264's
  cros-codecs-derived ones.

## Running

```bash
nix develop --command just verify   # the Verus proofs, also part of `just ci`
nix develop --command cargo test -p kodecs-h264-spike

# Differential fuzzing: cargo-fuzz needs a nightly the default shell lacks.
nix shell --inputs-from . rust-overlay#rust-nightly nixpkgs#cargo-fuzz --command bash -c \
	'cd kodecs-h264-spike/fuzz && mkdir -p corpus/differential && cargo fuzz run --fuzz-dir . differential corpus/differential ../../kodecs-h264/tests/data'
# Triage what it finds; -v lists each NAL unit and the new parser's result.
nix develop --command cargo run --example differential -p kodecs-h264-spike -- [-v] FILE...

# Kernel and call timings; pin to one core for steadier numbers.
nix develop --command taskset -c 2 cargo run --release --example mc_bench -p kodecs-h264-spike
```

## Differences found

The differential target ran clean for 45 minutes (3.7 million inputs) after
these were settled, 10 more (0.8 million) after the review fixes, and 10
more (0.7 million) after CodeRabbit's. Each difference was a bug in the new parsers, fixed, or
one of the kinds below, which `fuzz::compare` recognizes and skips.

Bugs in the new parsers, fixed:

- `log2_max_mv_length` limited to 15 instead of 16 (E.2.1).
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

- `forbidden_zero_bit` set.
- Forbidden three-byte sequences after the syntax it reads.
- `abs_diff_pic_num_minus1` reaching `MaxPicNum`.
- A `level_idc` outside Table A-1.
- A slice header that runs into the stop bit.

Scope, where the new parsers return `Unsupported` and the old ones parse:
interlaced, non-4:2:0, and high-bit-depth SPSs; data partitioning; SP and SI
slices. Level overruns (frame size, DPB size, reference counts) are rejected
by design. Both reject slice groups (FMO).

## Measurements

Verus 0.2026.11.22: 119 items verified in about 3 seconds.

| Area | Proof lines | Code lines | Ratio |
|---|---|---|---|
| Parsers | 361 | 1152 | 0.31 |
| Motion compensation call site | 237 | 201 | 1.18 |
| Total | 598 | 1353 | 0.44 |

Proof lines are specs, invariants, asserts, and lemmas; the kernels and the
plain-Rust differential check are outside both counts.

`mc_bench` on a Ryzen 9 5900XT pinned to one core, in nanoseconds per 16x16
block, best of three runs:

| Kernels | H | V | HV | `predict` |
|---|---|---|---|---|
| Scalar | 722 | 723 | 3344 | 1938 |
| Intrinsics | 44.7 | 44.1 | 84.0 | 111.1 |
| `global_asm!` | 42.0 | 40.7 | 73.4 | 103.8 |

An earlier measurement, without the runtime check below, had `global_asm!` 9,
11, and 16% ahead of intrinsics on H, V, and HV, and 8% on `predict`.

The safe `mc::filter` around the assembly costs about 4 ns per call (73.5
against 69.5 ns for HV called directly). About 1.5 ns of that is a runtime
check of the kernels' contract, which guards callers Verus never saw: Rust
erases the precondition Verus proves at this crate's own calls. `predict`
first took 262 ns, with heap buffers for the intermediate block and a scalar
average; stack buffers and an AVX2 average brought it to 100.
