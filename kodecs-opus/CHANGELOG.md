# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Forked from `unsafe-libopus` 0.2.0. Developed in moq-dev/moq as `moq-opus`, then `kopus`, and first published as `kodecs-opus`.
- A safe API: `Encoder`, `Decoder` with its `Mapping`, `Error`, and the `packet` helpers.

### Changed

- The transpiled C API (`opus_*` functions, `*_ctl!` macros, `externs`, `varargs`) is private; callers use the safe API instead.

### Fixed

- SILK and hybrid packet loss concealment, and SILK DTX comfort noise, no longer saturate to full scale.
- No pointer subtraction across allocations: the 66 `offset_from` terms c2rust made of libopus's `OPUS_COPY`/`OPUS_MOVE` type check, undefined behavior when the buffers differ, are gone.
