# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0]

First release: the RTMP handshake, chunk codec, AMF0, and client and server session
state machines that moq-dev/moq's `moq-rtmp` vendored as its `rml` module, a fork of
rml_rtmp and rml_amf0 hardened for untrusted input. Sessions stamp messages from kio's
ambient clock, so a simulated clock drives them in tests.

### Fixed

- Acknowledgements carry the cumulative bytes received, modulo 2^32, as RTMP defines,
  instead of the bytes since the previous acknowledgement.
- `ChunkSerializer::set_max_chunk_size` refuses 0.
