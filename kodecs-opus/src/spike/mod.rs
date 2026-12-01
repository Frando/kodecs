//! Effort spikes for the safe Opus comparison (`kodecs-opus-harness/CANDIDATES.md`): slices of
//! the decoder written as safe Rust and checked bit for bit against the transpiled code they
//! replace. Test-only until the maintainer picks a path; the decoder quest promotes or deletes
//! them.

mod celt_frame;
mod pvq;
mod range;

#[cfg(test)]
mod compare;
