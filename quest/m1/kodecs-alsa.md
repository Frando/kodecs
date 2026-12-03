# [M] Add kodecs-alsa with runtime dlopen of libasound

## Goal

`kodecs-alsa` is a Linux-only workspace crate in `moq-dev/kodecs` (empty stub off Linux, matching `kodecs-v4l`) that provides a trimmed, safe ALSA PCM and device enumeration API backed by checked-in allowlisted bindings and runtime `dlopen` of `libasound.so.2`. Building `kodecs-alsa` requires no ALSA headers, `pkg-config`, or `libclang`; built binaries carry no `NEEDED libasound.so.2`; missing-library environments degrade cleanly through `load()` errors; and Linux `just ci` verifies both the missing-library path and real `dlopen` PCM streaming against ALSA's `null` device.

Non-goals: forking `cpal` (non-Linux platforms stay on upstream `cpal` in `moq-dev/moq`, and Linux audio integrates `kodecs-alsa`, pure-Rust `pulseaudio`, and `kodecs-pipewire` in `moq-dev/moq`); MIDI, sequencer, mixer, or high-level control APIs; `moq-dev/moq`'s integration and feature-flag flips (tracked in `moq-dev/moq`'s quest tree).

## Plan

Decided 2026-12-01 (maintainer, `/quest-plan`):

- Goal scope: ✅ ALSA + PipeWire in `kodecs` (rejected: ALSA/audio only; ALSA + PipeWire + VP8/VP9; Drop).
- Audio crate shape: ✅ `kodecs-alsa` only, no `cpal` fork (rejected: `kodecs-cpal` 1-crate fork; `kodecs-audio` cross-platform wrapper such as `miniaudio`). `cpal` is private to `moq-audio` and already has zero external runtime deps off Linux, so owning a thin Linux backend over `kodecs-pipewire`, pure-Rust `pulseaudio`, and `kodecs-alsa` avoids rebasing CoreAudio, WASAPI, AAudio, and WebAudio while keeping `kodecs-alsa` reusable outside MoQ.
- Public API surface: ✅ trimmed PCM + device enumeration API (~100 to 125 allowlisted `snd_*` symbols), dropping MIDI, sequencer, mixer, and `hctl` (rejected: full `alsa` 0.11 fork over all 1,422 `snd_*` functions). Matches `kodecs-v4l` and `kodecs-nvenc`'s trimmed-surface rule.
- Test coverage: ✅ real `dlopen` + headless `null` PCM tests in Linux `just ci` alongside unit and missing-library tests (rejected: unit/missing-lib tests only in `just ci`).

Implementation guidance:

- **Bindings and loader:** Check in allowlisted FFI bindings for `libasound` (`bindgen.sh` regeneration script kept beside them, no `build.rs` or `pkg-config` link step). Load `libasound.so.2` lazily via `libloading` into a `OnceLock` table, exposing `load() -> Result<(), LoadError>` with an injectable loader for tests (following `kodecs-nvenc`'s `Encoder::load` and `Loader`/`load_with`). Keep raw bindings private unless a caller needs a specific constant or type.
- **Trimmed safe surface (ported/adapted from Apache-2.0/MIT `alsa` 0.11 where helpful):** `PCM` (open, prepare, start, pause, drop, drain, recover, state, avail/delay, interleaved read/write), `HwParams` and `SwParams`, `Status` and `StatusBuilder` (including `TstampType::MonotonicRaw` / `Monotonic` and `AudioTstampType::LinkSynchronized` / `Compat`), `Format`, `Access`, `Direction`, `ValueOr`, `poll::Descriptors` and `poll::poll`, `device_name::HintIter`, `card::Iter` and minimal `Ctl`/`ctl::DeviceIter` for card/device enumeration, `config::{update, update_free_global}`, and `Error`. Include upstream attribution and license notices.
- **Verification in `just ci`:**
  - Export `KODECS_LIBASOUND = "${pkgs.lib.getLib pkgs.alsa-lib}/lib/libasound.so.2"` from the Linux Nix dev shell (`flake.nix`), beside the existing `KODECS_LIBOPUS_*` variables. A Nix shell sets no `LD_LIBRARY_PATH` and the NixOS merge-queue runners have no `/usr/lib`, so a bare `dlopen("libasound.so.2")` fails there. The real-library tests load that absolute path through the injectable loader and fail (never skip) when it is unset on Linux; the production loader keeps the `libasound.so.2` soname.
  - Confirm `kodecs-alsa` compiles with zero build-time `pkg-config` or linker flags (`readelf -d` on the test binary lists no `libasound.so.2` under `NEEDED`).
  - Unit-test missing-library behavior via a non-existent library path / injected loader returning `LoadError`.
  - Run a real Linux `dlopen` integration test opening ALSA's `null` PCM for playback and capture, negotiating hw/sw params, writing and reading frames, and querying status/timestamps.
- Register `kodecs-alsa` in workspace `Cargo.toml` and root `README.md`.
- Land with `release = false` for `kodecs-alsa` in `.release-plz.toml` until [its manual first publish and trusted publisher setup](/quest/m1/kodecs-alsa-trusted-publisher.md) are complete.
- Cross-repo follow-up (in `moq-dev/moq`, after publish): update `quest/m3/cpal-alsa-runtime.md`, `quest/m3/capture-alsa-link.md`, `quest/m3/cli-packaging.md`, and `quest/m3/pulseaudio-capture-period.md` to switch Linux audio in `moq-audio` to `kodecs-pipewire` + pure-Rust `pulseaudio` + `kodecs-alsa`.

## Hosts

- linux - builds and runs the real ALSA dlopen and null-PCM tests on Linux

## Related

- [kodecs-pipewire](/quest/m1/kodecs-pipewire/README.md) - sibling runtime-loaded Linux media crate for PipeWire audio, screen, and camera capture
- [Add kodecs-alsa's crates.io trusted publisher](/quest/m1/kodecs-alsa-trusted-publisher.md) - OIDC publishing setup after first release
