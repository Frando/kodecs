# Quests

## Goal

k264 is a fast H.264 decoder in Rust that is proven safe on any input. For
every byte stream, Verus and Kani prove it never reads or writes out of
bounds, never panics, and keeps its work and allocation within what the
stream's level limits allow. Its output is tested, not proven: every frame
matches the reference decoder bit for bit. Its speed is benchmarked against
OpenH264 and ffmpeg on every change.

Scope is progressive 8-bit 4:2:0 up to High profile. Interlaced, 4:2:2,
4:4:4, 10-bit, SVC, and MVC streams fail with an error, never a guess. Out of
scope: an encoder, and a proof that the output matches the H.264 spec (no
formal model of the spec exists, and the conformance streams test it far more
cheaply).

## Plan

Decided 2026-11-28 (maintainer, `/quest-plan` from a moq session on a Rust
OpenH264):

- Goal: ✅ plan the whole decoder, parked until the maintainer picks it up
  (rejected: plan only the spike; drop). The maintainer called it a fun side
  project with no consumer yet.
- Name: ✅ `k264`, free on crates.io (rejected: `veri264`, `proof264`,
  `safe264`, `avouch`, `hexproof`, `provenal`, `nalibi`).
- Home: ✅ `kixelated`, private (rejected: `moq-dev`, which brings its
  merge-queue standards on day one; `kixel-ai`, which holds work a live-media
  platform would not use; public, before there is anything to try). Transfer
  to `moq-dev` once moq-video wants it as its software fallback; GitHub
  keeps redirects.
- License: ✅ MIT OR Apache-2.0, matching moq so moq-video can depend on it
  (rejected: BSD-2-Clause throughout). Reused OpenH264 assembly keeps its
  BSD-2 notice.
- Speed: ✅ every benchmark reports k264 against OpenH264's decoder and
  ffmpeg's `h264`, with no fixed bar; a regression against k264's own last
  run fails (rejected: an OpenH264-parity gate; an ffmpeg-parity gate, which
  would fail nearly every early run).

Recommendations, not yet tested by the spike:

- A new decoder designed for Verus, not a port of OpenH264's C++. Its
  pointers into shared mutable context everywhere would make proofs painful,
  and c2rust, the transpiler rav1d used for dav1d, does not handle C++. Parse
  into validated types first, then reconstruct pixels.
- Reuse OpenH264's assembly kernels (BSD-2). ffmpeg's are LGPL and stay out,
  and so does anything copied from it. Write new kernels where profiling says
  OpenH264's are missing or slow.
- Verus and Kani cannot see into assembly. Each kernel gets a contract naming
  the memory it touches (pointer, stride, block size). Proofs show every Rust
  call site meets it, and the kernel itself is trusted. Proving the machine
  code (as AWS's s2n-bignum does in HOL Light) is out of scope.

## Skipped audits

- tree - no code yet; restore these when the first code lands
- deps - no code yet
- code - no code yet
- cost - no code yet
- docs - no code yet
- tests - no code yet
- instructions - no code yet
