# [M] Pure-Rust SPA types, POD codec, and interface dispatch in kodecs-pipewire

## Goal

`kodecs-pipewire` exists in the workspace with its `spa` module complete in pure Rust: checked-in allowlisted `spa_*` FFI struct/enum/constant definitions (no `bindgen`, `libclang`, or `cc` build script) and pure-Rust replacements for the `libspa` `static inline` C wrappers that PipeWire video and audio streaming require. Unit and ABI layout tests pass in `just ci` with zero C compilation and zero external runtime library linkage.

## Plan

Implements the `spa` foundation for [kodecs-pipewire](/quest/m1/kodecs-pipewire/README.md), using the decisions recorded there (trimmed 1-crate `pipewire-rs` 0.10 fork with pure-Rust SPA helpers, drop-in compatible with `moq-video`'s screen/camera capture and Linux audio streaming).

Scope of the `spa` module (matching what `moq-video/src/capture/pipewire.rs`, `moq-video/src/capture/pipewire/camera.rs`, and PipeWire audio streaming use):

- **Checked-in FFI definitions:** Allowlisted `spa_*` structs, enums, flags, and constants generated once from PipeWire/SPA headers via a checked-in `bindgen.sh` script (no `build.rs`, no `pkg-config`, no `cc`). Include MIT upstream attribution from `pipewire-rs` / `libspa`.
- **Pure-Rust replacements for `libspa-sys`'s `static inline` C wrappers:**
  - `spa_interface` / `spa_callbacks` vtable call helpers (`spa_api_method_*` / `spa_interface_call_*` equivalents used by `MainLoop`, `Context`, `Core`, `Registry`, `Stream`, and `LoopUtils`).
  - `spa_pod` / `spa_pod_builder` / `spa_pod_parser` / `spa_pod_object` / `spa_pod_choice` / `spa_pod_prop` serialization and deserialization (keeping `spa::pod::{Value, ChoiceValue, serialize::PodSerializer, deserialize::PodDeserializer}` compatible with `moq-video`).
  - `spa::buffer::{DataType, Buffer, Data, Chunk}`, `spa::meta` (cursor, header, video crop/damage/transform), `spa::param::format` (`MediaType`, `MediaSubtype`, `FormatProperties`), `spa::param::video` (`VideoFormat`, `VideoInfoRaw`, `VideoInfo`), `spa::param::audio` (`AudioFormat`, `AudioInfoRaw`, `AudioChannel`), `spa::param::ParamType`, and `spa::utils::{ChoiceEnum, Fraction, Rectangle, Direction, HookList, Id, Result}`.
  - Drop unused SPA modules (MIDI/control, Bluetooth, Vulkan/DRM modifiers not used by DMA-BUF video, unused node commands).
- **Verification in `just ci`:**
  - Unit tests covering POD round-trip serialization/deserialization (video format ranges with `ChoiceEnum`, DMA-BUF modifier lists, audio raw format negotiation, cursor/crop metadata) and alignment/padding invariants of SPA POD frames.
  - Size and offset assertions for key ABI structs (`spa_pod`, `spa_chunk`, `spa_data`, `spa_buffer`, `spa_meta`, `spa_video_info_raw`, `spa_audio_info_raw`, `spa_interface`) so layout drift fails immediately.
  - Empty stub off Linux (`#[cfg(target_os = "linux")]`) so macOS and Windows `just ci` stay green.
- Register `kodecs-pipewire` in workspace `Cargo.toml` `members` (so `cargo test --workspace` builds and runs these tests). The root `README.md` lists published crates, so the client quest adds it there.
- Set `publish = false` in `kodecs-pipewire/Cargo.toml`. Each landing on `main` publishes every crate version crates.io lacks, so without it this quest would ship an SPA-only 0.1.0 that crates.io never lets us replace; [the client quest](/quest/m1/kodecs-pipewire/client.md) removes it.

## Hosts

- linux - exercises the Linux-only SPA ABI and POD tests

## Waiting

- Maintainer: Both moq-video capture and cpal playback call `Data::data()`. Upstream returns a mutable slice even on a read-only mapping. Which caller should adapt to make access safe?
  - Use `data()` for reading and `data_mut()` for writing (Recommended) - capture keeps its call and playback explicitly requests writable memory.
  - Keep `data()` for writable buffers and add `as_slice()` for reading - playback keeps its call and capture switches accessors.
