# kodecs-rtmp

Networking-agnostic [RTMP](https://en.wikipedia.org/wiki/Real-Time_Messaging_Protocol) in pure Rust: the handshake, the chunk/message codec, AMF0, and the client and server session state machines.
Feed the sessions the bytes read from a socket and write back the bytes they return; no librtmp or ffmpeg.

A fork of [rml_rtmp and rml_amf0](https://github.com/KallDrexx/rust-media-libs), hardened for untrusted input: bounded connection state and AMF0 nesting, no allocation per received AMF0 value, and no panics on malformed input.
[moq-rtmp](https://crates.io/crates/moq-rtmp) uses it to bridge RTMP to Media over QUIC.

Licensed under [MIT](LICENSE), as the upstream crates are.
