# [M] Cargo-native test inputs on every OS

## Goal

`just ci` passes natively on Windows, so the Nightly `windows` job goes green, because kodecs-opus-harness's C libopus references and RFC 8251 vectors come from one cargo-native pipeline every OS uses, the Nix shell included. A test missing its inputs still fails, never skips.

## Plan

The Nightly `windows` job (https://github.com/moq-dev/kodecs/pull/33) fails (https://github.com/moq-dev/kodecs/actions/runs/46738916705): `examples/report.rs` mutates its `DirBuilder` only on Unix, an `unused_mut` under `-D warnings` elsewhere, and the harness's tests panic off Nix, reading `KODECS_LIBOPUS_1_3_1`, `KODECS_LIBOPUS_1_6_1`, `KODECS_OPUS_COMPARE`, and `KODECS_OPUS_TESTVECTORS` from flake.nix.

Maintainer decisions (2026-12-01, /quest-run):

- Windows runs these tests rather than skipping them (rejected: skip them on Windows, loudly).
- Cargo and `cc`, one pipeline on every OS: a build script compiles pinned libopus 1.3.1 and 1.6.1 plus `opus_compare.c` with the flake's no-SIMD, no-RTCD flags, and the Nix shell uses that same build. Hash-pinned data archives (RFC 8251's vectors, later PR 18's H.264 conformance archives) come from one checked-in manifest (URL and SHA-256) that a `just` recipe fetches into a cache, with no network inside `build.rs`; a flake that still needs one reads the same manifest. Drop the env vars and flake derivations this replaces. Rejected: Pixi or conda everywhere (breaks from the org's Nix stack), Nix cross-building mingw DLLs and publishing them, vcpkg on Windows (a second pipeline).
- Keep the harness loading the two libopus releases as separate shared libraries at runtime, unless a change is justified.

Agent: pin the libopus sources by SHA-256 tarballs in the same manifest, not git submodules: one pinning mechanism for sources and data, the same bytes the flake built (so the move is checkable bit for bit), and no submodule checkout, which main's `queue-build.yml` would not do for the PR that adds one.
