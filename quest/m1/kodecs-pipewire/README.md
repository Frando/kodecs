# Runtime-loaded PipeWire crate (kodecs-pipewire)

## Goal

`kodecs-pipewire` is a single Linux-only workspace crate in `moq-dev/kodecs` (empty stub off Linux) that folds a trimmed `pipewire-rs` 0.10 + `libspa` 0.10 API into one zero-build-dep crate, loading `libpipewire-0.3.so.0` at runtime via `dlopen` and implementing the required SPA inline helpers in pure Rust. Downstream callers (including `moq-dev/moq`'s `moq-video` screen/camera capture and Linux audio streaming) compile with no `libpipewire-0.3-dev`, `libclang`, `bindgen`, or C compiler, ship binaries with no `NEEDED libpipewire-0.3.so.0`, degrade cleanly when `libpipewire-0.3.so.0` is absent, and pass real private-daemon tests in Linux `just ci`.

Non-goals: porting unused `pipewire-rs` server, filter, link, metadata, or MIDI modules; implementing the PipeWire native wire protocol from scratch; `moq-dev/moq`'s migration from upstream `pipewire` to `kodecs-pipewire` (planned in `moq-dev/moq`'s quest tree).

## Plan

Decided 2026-12-01 (maintainer, `/quest-plan`):

- Goal scope: ✅ ALSA + PipeWire in `kodecs` (rejected: ALSA/audio only; ALSA + PipeWire + VP8/VP9; Drop).
- PipeWire crate shape: ✅ 1-crate `pipewire-rs` fork (`kodecs-pipewire`) with `dlopen("libpipewire-0.3.so.0")` + pure-Rust SPA helpers (rejected: clean minimal `kodecs-pipewire` from scratch, which would force rewriting `moq-video`'s ~3,700 lines of PipeWire capture; pure-Rust PipeWire wire protocol such as `pipewire-native`, which carries high DMA-BUF/protocol risk).
- Public API surface: ✅ trimmed `pipewire-rs` 0.10 fork keeping streaming, registry, video, and audio SPA types drop-in compatible with `moq-video` and Linux audio (rejected: full `pipewire-rs` + `libspa` fork of all ~18k lines and every SPA inline wrapper).
- Test coverage: ✅ real `dlopen` + private headless `pipewire` daemon tests in Linux `just ci`, plus `readelf -d` and missing-library verification (rejected: unit/missing-lib tests only in `just ci`).

Final epic verification once every child merges: confirm root `README.md` lists `kodecs-pipewire`, verify `just ci` passes with zero `NEEDED libpipewire-0.3.so.0` and zero build-time `cc`/`bindgen` dependencies in `kodecs-pipewire/Cargo.toml`, and note the cross-repo follow-up in `moq-dev/moq` to switch `moq-video` (and Linux audio) to `kodecs-pipewire` and enable `pipewire` by default.

## Related

- [Add kodecs-alsa with runtime dlopen of libasound](/quest/m1/kodecs-alsa.md) - sibling runtime-loaded Linux audio crate
- [Add kodecs-pipewire's crates.io trusted publisher](/quest/m1/kodecs-pipewire-trusted-publisher.md) - OIDC publishing setup after first release
