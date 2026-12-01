# [L] Decode Opus without unsafe code

## Goal

`kodecs-opus`'s decode path runs on the path the maintainer picks:
multistream float decode, PLC, gain, reset, and the packet parse helpers moq-audio
calls, all in modules under `#![forbid(unsafe_code)]` and passing the harness's
correctness bar. moq-audio decodes through that safe API, with no `unsafe`
block of its own.

## Plan

Start only after the maintainer picks a path, below.
[`kodecs-opus-harness`](/kodecs-opus-harness/README.md) is the correctness bar's check: its
tests diff kodecs-opus against C libopus 1.3.1, and its `report` example holds any other
candidate to the C release it ports. Its benches and the spikes in `kodecs-opus/src/spike/`
measure each step; the losing paths' spikes are deleted once the pick is made.

Record what the picked path still lacks for encoding in
[the encoder quest](/quest/m1/opus-safe/encoder.md)'s Plan.

## Waiting

- Maintainer: Which path makes kodecs-opus's decoder safe? [CANDIDATES.md](/kodecs-opus-harness/CANDIDATES.md) compares the four on correctness, CPU, binary size, and work, measured by the harness.
  - (a) Convert kodecs-opus in place, module by module (Recommended) - the only candidate bit-exact today (every stream, loss pattern, vector, and encode against C 1.3.1), so each module lands on its own behind the harness; 3 to 4 L decoder quests, and the spike slice matched on its first run
  - (b) Adopt opus-pure - no conversion, but it is not bit-exact to 1.6.1 for hybrid, CELT, or concealment, errors on every lost surround packet, and keeps SIMD intrinsics inline in 10 codec modules; meeting the bar means upstream reworking its design
  - (c) Port C libopus to idiomatic Rust from scratch - cleaner types, but 1.5 to 2 times (a)'s work, landing all at once with nothing to check against along the way
  - (d) Write our own from RFC 6716 and RFC 8251 - the RFC leaves the float DSP to the C reference code, so bit-exactness means transcribing it, which makes this (c) at greater cost
