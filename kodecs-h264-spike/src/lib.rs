//! A spike: H.264 header parsers and a motion compensation kernel, proven with Verus.

pub mod bits;
pub mod fuzz;
pub mod mc;
pub mod parser;
pub mod pps;
pub mod scaling;
pub mod slice;
pub mod sps;
