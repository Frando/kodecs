# [S] kodecs-nvenc reads driver status codes as integers

## Goal

No NVENC or NVDEC driver call's return value is read as a Rust enum, so a
status code a newer driver adds is an error, not undefined behavior. A test
calls a fake driver function returning an unlisted code and gets an error.

## Plan

Decided 2026-12-01 (maintainer, /quest-run): ✅ change `cuvid::Api`'s public return type to a status newtype, breaking (rejected: keep `CUresult`).

Found by the code audit ([moq-dev/kodecs#23](https://github.com/moq-dev/kodecs/pull/23)) (2026-11-30). The NVENC
function types in `safe/api.rs` return `NVENCSTATUS`, a `#[repr(u32)]` enum
(`sys/linux_sys/nvEncodeAPI.rs`), and `cuvid.rs`'s return cudarc's
`CUresult`, also a Rust enum. A value outside either enum is undefined
behavior the moment it is returned.

- NVENC: declare `safe/api.rs`'s status-returning function types (those
  returning `NVENCSTATUS`; `GetLastErrorString` keeps its `*const c_char`) as
  returning `u32` (same ABI) and convert the `NV_ENCODE_API_FUNCTION_LIST` fields with `transmute` at
  load, then map the integer to `NVENCSTATUS` or an "unknown status" error.
  Private; the `sys` types stay as generated.
- NVDEC: `cuvid::Api`'s public fields return a `#[repr(transparent)]` status
  newtype over `u32` instead of `CUresult`, with a conversion to `CUresult` or
  an "unknown status" error. Breaking: ship it as the next minor version with a
  `MIGRATE.md` entry, and convert at each call in moq-video's NVDEC backend
  when moq bumps it.
- Record in `sys/mod.rs` that the bindgen config should emit these as
  constants or newtypes when the bindings are next regenerated.
