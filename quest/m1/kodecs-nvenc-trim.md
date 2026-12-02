# [M] kodecs-nvenc drops the wrapper API nothing calls

## Goal

kodecs-nvenc's safe wrapper exposes what moq-dev/moq's NVENC encoder and NVDEC
decoder use, its two dlopen loaders share one implementation, and no public
conversion can panic. Breaking changes ship as one version with a `MIGRATE.md`
entry.

## Plan

Decided 2026-12-01 (maintainer, /quest-run): ✅ return the picture type from `Submission::finish` and delete `BitstreamLock`'s other getters (rejected: delete all four getters).

Found by the code audit ([moq-dev/kodecs#23](https://github.com/moq-dev/kodecs/pull/23)) (2026-11-30), which already
dropped the 15 NVENC table entries nothing called and lifted the crate-wide lint
allow. moq-dev/moq's `main` still uses its in-tree `moq-nvenc`, whose API
matches.

Public, unused by moq:

- `Encoder::{get_encode_guids, get_preset_guids, get_profile_guids,
  get_supported_input_formats}` (about 200 lines, four copies of the same
  count-then-fill code, used only by doc examples), which frees 8 more table
  entries; `EncoderInitParams::display_aspect_ratio`;
  `Session::{register_cuda_resource, get_encoder}`;
  `Buffer::try_lock`, `Bitstream::try_lock`, and the unsafe `BufferLock::write`.
- `BitstreamLock::{frame_index, timestamp, duration, picture_type}`: no caller
  reaches them, because `Submission::finish` returns only bytes, and moq parses
  the Annex B stream to find keyframes instead. `finish` returns the picture
  type with the bytes, and the four getters go; moq's NVENC path can then drop
  its keyframe scan when it bumps the version.
- `NVENCSTATUS::{result, result_without_string}`: make them `pub(crate)`. A
  trait impl can't be private, so replace `From<NVENCSTATUS> for ErrorKind`,
  which hits `unreachable!` on success, with a private helper
  `result_without_string` calls.
- `builders.rs`: `NV_ENC_REGISTER_RESOURCE::{new, pitch}` and
  `NV_ENC_PIC_PARAMS::end_of_stream` each have one caller; inline them.
- `Session` holds an `Arc<Encoder>` though `Encoder` is not `Send`, and
  `EncoderInput::encoder` returns `&Arc<Encoder>`; use `Rc`, or make `Encoder`
  `Send` if the driver allows moving a session between threads.

Private:

- `cuvid.rs` repeats the encoder's dlopen loader (try each library, leak the
  handle, resolve symbols) but drops per-library failures and returns
  `&'static str` rather than `LoadError`; share one loader.
- The single-method `Loader` trait exists for one test double; pass
  `Result<EntryPoints, LoadError>` to `load_with`.
- `EncoderInitParams::encode_config` writes `param.encodeConfig`, which
  `start_session` overwrites.

## Waiting

- Maintainer: How should the NVENC wrapper share ownership of an encoder?
  - Use `Rc<Encoder>` (Recommended) - the draft preserves the documented single-thread session contract.
  - Support moving the encoder between threads - establish the driver and CUDA context requirements before adding a `Send` implementation.
