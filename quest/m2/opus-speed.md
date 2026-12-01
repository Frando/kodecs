# [L] Profile kodecs-opus and add Verus-proven SIMD kernels where measured

## Goal

`kodecs-opus` (decode and encode) is profiled against SIMD-enabled C libopus
1.6.1 on `kodecs-opus-harness`'s swole benchmarks, and any hot DSP kernels
where SIMD delivers a meaningful speedup live in isolated kernel modules whose
`unsafe` wrappers have Verus-proven memory contracts and are checked against
their safe scalar Rust twins. All codec logic outside those kernel modules
stays under `#![forbid(unsafe_code)]`.

## Plan

- Per the 2026-12-01 [opus-safe decision](/quest/m1/opus-safe/README.md),
  measure first before adding any `unsafe` code: compare the finished safe
  scalar 1.6.1 port against a SIMD-enabled C libopus 1.6.1 build on decode
  (SILK, hybrid, CELT, 5.1 surround) and encode (SILK, hybrid, CELT).
- If scalar safe Rust is already fast enough (or auto-vectorizes cleanly with
  minor safe loop restructuring), finish with safe optimizations and add no
  `unsafe` at all.
- Where profiling justifies explicit SIMD (for example, CELT pitch
  autocorrelation, MDCT/FFT butterflies, or SILK inner products), follow
  [kodecs-h264's kernel pattern](/quest/m1/kodecs-h264/README.md):
  - Isolate `unsafe` strictly inside small dedicated kernel modules with
    runtime CPU dispatch (x86_64 AVX2/SSE, arm64 NEON), keeping every codec
    module under `#![forbid(unsafe_code)]`.
  - Prove every `unsafe` wrapper's memory contract (slice lengths, strides,
    alignment) with Verus so call sites cannot violate safety.
  - Keep the safe scalar Rust implementation as the twin and fallback: test
    every kernel against its scalar twin (bit-exact for integer SILK kernels;
    bit-exact or tight verified SNR bound for float CELT kernels, keeping the
    scalar path bit-exact to scalar C 1.6.1).
- Report before/after swole instruction counts and wall-clock benchmarks on
  every stream in the PR body.

Public API: none. Wire: none.

## Required

- [Opus without unsafe code](/quest/m1/opus-safe/README.md) - completes the safe scalar libopus 1.6.1 decoder and encoder that this profiles
