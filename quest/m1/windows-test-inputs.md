# [S] Windows just ci passes without the Nix-built test inputs

## Goal

The Nightly `windows` job's `just ci` passes. Today it can't: tests in the default members read
inputs only the Nix dev shell provides, and Windows has no Nix.

- kodecs-opus-harness loads C libopus from `KODECS_LIBOPUS_1_3_1` and `KODECS_LIBOPUS_1_6_1`,
  and reads `KODECS_OPUS_COMPARE` and `KODECS_OPUS_TESTVECTORS`. Its tests panic when they're unset.
- `just test` sets `KODECS_H264_CONFORMANCE` by running `nix build .#h264-conformance`
  (moq-dev/kodecs#18), so on Windows the recipe fails before any test runs.

## Plan

`just verify` already sets the pattern: off Linux it skips, says so, and leaves the proof to the
merge queue. Whatever this picks, a test with no inputs must still fail on Linux. It may only be
left out of Windows `just ci`, and loudly.

## Waiting

- Maintainer: how should Windows `just ci` handle the tests that read Nix-built inputs (C libopus and the Opus test vectors for kodecs-opus-harness, the H.264 conformance archives for kodecs-h264-harness)?
  - Skip them on Windows, saying so (Recommended) - `just test` leaves out kodecs-opus-harness's tests and the conformance test there, printing that the merge queue runs them, as `just verify` does. The Windows job keeps covering every crate's own code.
  - Provide the inputs natively - build or fetch libopus 1.3.1 and 1.6.1 (without SIMD, as the flake builds them) and download the conformance archives on Windows. Full coverage, but it doubles the input pipeline outside Nix.
