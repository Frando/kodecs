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
	'cd kodecs-h264-spike/fuzz && cargo fuzz run --fuzz-dir . differential corpus/differential ../../kodecs-h264/tests/data'
# Triage what it finds; -v lists each NAL unit and the new parser's result.
nix develop --command cargo run --example differential -p kodecs-h264-spike -- [-v] FILE...

# Kernel and call timings; pin to one core for steadier numbers.
nix develop --command taskset -c 2 cargo run --release --example mc_bench -p kodecs-h264-spike
```

## Differences found

The differential target ran clean for 45 minutes (3.7 million inputs) after
these were settled. Each difference was a bug in the new parsers, fixed, or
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
| Parsers | 361 | 1148 | 0.31 |
| Motion compensation call site | 242 | 203 | 1.19 |
| Total | 603 | 1351 | 0.45 |

Proof lines are specs, invariants, asserts, and lemmas; the kernels and the
plain-Rust differential check are outside both counts.

`mc_bench` on a Ryzen 9 5900XT pinned to one core, in nanoseconds per 16x16
block, best of three runs:

| Kernels | H | V | HV | `predict` |
|---|---|---|---|---|
| Scalar | 720 | 715 | 3485 | 1955 |
| Intrinsics | 44.1 | 43.6 | 84.7 | 108.6 |
| `global_asm!` | 40.3 | 38.8 | 71.2 | 100 |

The safe, proven `mc::filter` around the assembly costs about 2.5 ns per call
(71.4 against 68.8 ns for HV called directly). `predict` first took 262 ns,
with heap buffers for the intermediate block and a scalar average; stack
buffers and an AVX2 average brought it to 100.
