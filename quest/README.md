# Quests

## Goal

kodecs-h264 is an H.264 decoder and real-time encoder in Rust and assembly. What sets
it apart is latency, encoding above all: the time from a captured frame to its
last encoded byte, and from a frame's last received byte to the decoded picture,
should be lower than OpenH264 and x264 `--tune zerolatency` can manage, with
no worse speed or compression. It
is meant as the software codec for live media such as moq-video, replacing
OpenH264 there.

Decoder output matches the reference decoder bit for bit, and every stream the
encoder writes decodes identically in kodecs-h264, ffmpeg, and OpenH264. Code is safe
Rust except the wrappers around SIMD and assembly kernels, whose memory
contracts are proven met at every call site. The parsers of untrusted bytes are
proven to bound work and allocation by the stream's level limits. Speed,
compression, and latency are benchmarked against OpenH264, x264, and ffmpeg on
every change.

Scope is progressive 8-bit 4:2:0 up to High profile. Interlaced, 4:2:2, 4:4:4,
10-bit, SVC, and MVC streams fail with an error, never a guess. Out of scope:
hardware encoders and decoders, and a proof that the output matches the H.264
spec (no formal model of the spec exists, and the conformance streams test it far
more cheaply).

## Plan

Decided 2026-12-01 (maintainer, /quest-run,
https://github.com/moq-dev/moq/pull/10054#issuecomment-7297615254): ✅ every
kodecs crate is named `kodecs-<codec>`, so `k264` is `kodecs-h264`; this
supersedes the 2026-11-28 name below (rejected: keeping the short names;
other naming schemes).

Decided 2026-11-28 (maintainer, the first `/quest-plan`, draft PR
[#1](https://github.com/kixelated/k264/pull/1)), still standing:

- Name: ✅ `k264`, free on crates.io (rejected: `veri264`, `proof264`,
  `safe264`, `avouch`, `hexproof`, `provenal`, `nalibi`).
- Home: ✅ `kixelated`, private (rejected: `moq-dev`, which brings its
  merge-queue standards on day one; `kixel-ai`, which holds work a live-media
  platform would not use; public, before there is anything to try). Transfer
  to `moq-dev` once moq-video wants it; GitHub keeps redirects.
- License: ✅ MIT OR Apache-2.0, matching moq so moq-video can depend on it
  (rejected: BSD-2-Clause throughout).

Decided 2026-11-28 (maintainer, the second `/quest-plan`), replacing the rest of
#1's plan:

- Scope: ✅ a decoder and an encoder, decoder first (rejected: decoder only, as
  #1 planned; encoder first). The decoder is the oracle the encoder's output is
  checked against, and its kernels (motion compensation, transforms, deblocking)
  are half the encoder's.
- Starting code: ✅ clean-room Rust with new kernels, studying OpenH264
  (BSD-2) and [edge264](https://github.com/tvlabs/edge264) (BSD-3) for spec edge
  cases and layout (rejected: porting OpenH264's C++, which brings the
  pointer-heavy shared state and SSE2-era kernels kodecs-h264 means to beat; reusing
  OpenH264's assembly, which brings NASM and its calling convention for kernels
  to be rewritten for AVX2, AVX-512, and the 8x8 transform anyway; porting
  edge264, which ties kodecs-h264 to C vector extensions). x264, ffmpeg, and
  [Kyber](https://gitlab.com/kyber) (VideoLAN's low-latency stack: AGPL, and its
  software path is stock x264 `ultrafast` + `zerolatency`) are copyleft:
  benchmark against them, never read their source while writing kodecs-h264's.
- Kernels: ✅ hot kernels in `global_asm!`, glue in `core::arch` intrinsics,
  chosen once at startup by CPU features (x86-64 AVX2 and AVX-512, arm64 NEON,
  dotprod, and SVE2), each with a scalar Rust twin (rejected: NASM with
  `x86inc.asm`, which adds a build-time tool and a `build.rs`; intrinsics only,
  which loses where LLVM spills registers: CABAC, 6-tap interpolation,
  deblocking, SATD). The [spike](/quest/m0/spike.md) tests this choice against
  intrinsics on one kernel.
- Verification: ✅ Verus and Kani where untrusted input has leverage: NAL,
  parameter-set, and slice-header parsing, reference picture management, and
  the memory contract at every kernel call site. Kani also proves the scalar
  transforms, deblocking, and interpolation equal the spec's equations. The hot
  paths (CABAC, SIMD, motion search, mode decision) are checked by bit-exact
  conformance, differential fuzzing, and sanitizers instead (rejected: Verus
  over the whole decoder, as #1 planned, a proof cost that fights every
  optimization; no proofs, which leaves the parsers where H.264 CVEs live
  unproven).
- Encoder priority: ✅ real-time and low latency first, then offline
  compression (rejected: offline High profile first, which delays a usable
  live encoder until lookahead, B-frames, and mb-tree land; live only). The
  maintainer: real-time latency is the difference maker, especially for
  encoding.
- Benchmarks: ✅ report speed, latency, and compression against OpenH264,
  x264, and ffmpeg, failing only on kodecs-h264's regression against its own last run
  (rejected: a parity gate against OpenH264, which would fail every early run).
- Milestones: ✅ unparked; m0 starts now (rejected: parked until picked up, as
  #1 had them).

Milestones: [m0](/quest/m0/README.md) proves the harness and approach,
[m1](/quest/m1/README.md) is the decoder, [m2](/quest/m2/README.md) the
real-time encoder, and [m3](/quest/m3/README.md) offline compression.

## Skipped audits

- tree - no code beyond a skeleton; the harness restores these when it lands code
- deps - no code yet
- code - no code yet
- cost - no code yet
- docs - no code yet
- tests - no code yet
- instructions - no code yet
- invariants - no code yet
