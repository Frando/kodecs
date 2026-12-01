//! Bindings for the [NVIDIA Video Codec SDK](https://developer.nvidia.com/video-codec-sdk).
//!
//! The raw bindings can be found in [`sys`].
//! Parts of the API have been wrapped in [`safe`].
//!
//! Feel free to contribute!
//!
//! ---
//!
//! # Encoding
//!
//! These bindings target NVENC API 12.1. NVIDIA's
//! [programming guide](https://docs.nvidia.com/video-technologies/video-codec-sdk/13.0/nvenc-video-encoder-api-prog-guide/index.html)
//! describes the Video Codec SDK 13.0 C API.
//!
//! The main entrypoint for the encoder API is the [`Encoder`] type.
//!
//! Usage follows this structure:
//! 1. On Linux, call [`Encoder::load`] to check driver support before creating a CUDA context.
//! 2. Open the encoder with [`Encoder::initialize_with_cuda`], then configure it and call
//!    [`Encoder::start_session`] to begin a [`Session`].
//! 3. Allocate input [`Buffer`]s or map [`RegisteredResource`]s, and allocate output [`Bitstream`]s.
//! 4. Submit frames with [`Session::encode_picture`] and use [`Submission::finish`] to get the
//!    encoded bytes and recover the buffers.
//!
//! # Decoding
//!
//! [`cuvid`] exposes the NVDEC (CUVID) entry points as a dlopen'd function
//! table; there is no higher-level safe wrapper yet.

#![warn(missing_docs)]
#![allow(
	clippy::all,
	clippy::pedantic,
	rustdoc::all,
	reason = "vendored third-party bindings: keep the workspace's `clippy -D warnings` and `rustdoc -D warnings` from churning upstream code (broken intra-doc links, the strict clippy lints the crate opted into, etc.)"
)]

pub mod cuvid;
pub mod safe;
pub mod sys;

pub use safe::*;
