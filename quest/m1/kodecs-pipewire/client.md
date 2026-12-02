# [M] Runtime dlopen PipeWire client and private-daemon tests in kodecs-pipewire

## Goal

`kodecs-pipewire` loads `libpipewire-0.3.so.0` at runtime via `dlopen` (checked-in allowlisted `pw_*` bindings, zero `pkg-config` or linker flags) and exposes the trimmed `pipewire-rs` 0.10 client API needed by `moq-video` (screen and camera capture) and Linux audio capture/playback. Binaries carry no `NEEDED libpipewire-0.3.so.0`, missing-library environments return a clean `LoadError` from `load()`, and Linux `just ci` verifies real `dlopen` connection, registry enumeration, and stream open against a private headless PipeWire daemon.

## Plan

Builds on [the pure-Rust SPA module](/quest/m1/kodecs-pipewire/spa.md) using the decisions recorded in [kodecs-pipewire](/quest/m1/kodecs-pipewire/README.md).

Implementation guidance:

- **Checked-in `pw_*` bindings and `dlopen` loader:** Generate allowlisted `pw_*` types and function signatures via `bindgen.sh` (only the symbols the trimmed client uses, no `build.rs` link step). Load `libpipewire-0.3.so.0` lazily via `libloading` into a `OnceLock` table, exposing `load() -> Result<(), LoadError>` with an injectable loader for tests (following `kodecs-nvenc`'s `Encoder::load` and `Loader`/`load_with`).
- **Trimmed `pipewire-rs` 0.10 client surface (drop-in for `moq-video` and audio streaming):**
  - `init()` keeps upstream's infallible signature so `moq-video`'s call sites compile unchanged; callers run `load()` at setup to choose the PipeWire path, and when the library is absent `init()` is a no-op and constructors such as `MainLoop::new` return errors, never panics. Plus `MainLoop`, `ThreadLoop`, `Loop`, `Context`, `Core`, `Registry`, `Proxy`, `Node` (for binding camera/audio nodes and listening to params), `Stream` (connect, flags, listener, dequeue/queue buffers, DMA-BUF + MemFd/MemPtr data access, `update_params`, `trigger_process`, state transitions), `Properties` / `properties!` macro, `Channel` (cross-thread wake into `MainLoop`), and `types::ObjectType`.
  - `Metadata` with its property listener, read-only: cpal 0.18's PipeWire host, behind `moq-audio`'s `pipewire` feature, watches WirePlumber's `default` metadata and raises `DeviceNotAvailable` when the default device goes away, which `moq-audio` reopens playback on.
  - Drop unused server, filter, link, client-node, and module-factory wrappers.
- Remove the `publish = false` [the SPA quest](/quest/m1/kodecs-pipewire/spa.md) set, so the first release carries the client, and list `kodecs-pipewire` in the root `README.md`.
- Land with `release = false` for `kodecs-pipewire` in `.release-plz.toml` until [its manual first publish and trusted publisher setup](/quest/m1/kodecs-pipewire-trusted-publisher.md) are complete.
- **Verification in Linux `just ci`:**
  - Add `pipewire` to the Linux Nix dev shell (`flake.nix`) so the private-daemon test can start the `pipewire` binary, and export `KODECS_LIBPIPEWIRE = "${pkgs.lib.getLib pkgs.pipewire}/lib/libpipewire-0.3.so.0"` beside the existing `KODECS_LIBOPUS_*` variables. A Nix shell sets no `LD_LIBRARY_PATH` and the NixOS merge-queue runners have no `/usr/lib`, so a bare `dlopen("libpipewire-0.3.so.0")` fails there. The real-library tests load that absolute path through the injectable loader and fail (never skip) when it is unset on Linux; the production loader keeps the soname.
  - Verify `readelf -d` on the test binary lists no `libpipewire-0.3.so.0` under `NEEDED`.
  - Unit-test missing-library behavior via a non-existent library path / injected loader returning `LoadError`.
  - Spawn a private headless `pipewire` daemon in a temporary `XDG_RUNTIME_DIR` (with a minimal test config using the dummy/support driver and no hardware or D-Bus dependency), connect via `kodecs-pipewire`, enumerate the registry, and open/negotiate a loopback/dummy audio or video stream to prove real `libpipewire-0.3.so.0` ABI compatibility on every PR.
  - In the same private daemon, bind a `default` metadata object and receive a property callback when a test sets a key on it, so the listener cpal relies on is proven here rather than only downstream.
  - Ensure child daemon cleanup uses the spawned child's PID/process group (never `pkill`).

## Hosts

- linux - builds and runs the real libpipewire dlopen and private-daemon tests on Linux

## Required

- [Pure-Rust SPA types, POD codec, and interface dispatch in kodecs-pipewire](/quest/m1/kodecs-pipewire/spa.md) - client API and streams depend on the pure-Rust SPA module
