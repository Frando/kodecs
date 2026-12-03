//! Scalar, non-ML Opus core, ported from libopus 1.6.1.
#![forbid(unsafe_code)]
// The staged core gains its first codec callers as the CELT and SILK ports land.
#![allow(dead_code)]

mod config;
mod error;
pub(crate) mod math;
pub mod packet;
pub(crate) mod range;

pub use error::Error;
