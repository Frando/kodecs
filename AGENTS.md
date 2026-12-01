kodecs-h264 is an H.264 decoder and real-time encoder in Rust and assembly. See [quest/README.md](quest/README.md) for its goal and settled decisions.

# Required

- Clean room: work from the ITU-T H.264 spec, papers, and permissively licensed code such as OpenH264 and edge264, keeping any copied code's notice. Don't read or copy x264, ffmpeg, or other copyleft codec source while writing kodecs-h264 code; benchmarking against them is fine.
- `unsafe` lives only in the wrappers around SIMD and assembly kernels. Each wrapper states the memory contract its kernel relies on (pointers, strides, block size), and each kernel has a scalar Rust twin that tests compare it against.
- Decoder output matches the reference bit for bit. A stream outside the supported scope gets an error, never a guess.

# Development

PRs target `main`. Run `just ci` before pushing (`.githooks/pre-push` runs it); outside the dev shell, run `nix develop --command just ...`. Verus is in `nix develop .#verus` (Linux).

Quests: before any work, run `quest context` and follow it, or read https://github.com/kixel-ai/quest/blob/main/docs/context.md where `quest` is not installed, unless this session already holds its rules.
