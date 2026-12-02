# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0]

First release: the live-mode parts of srt-protocol 0.4.4 that moq-dev/moq's `moq-srt`
uses, hardened for untrusted input. Time is kio's `Instant`, so a simulated clock drives
it in tests.

### Removed

- Rendezvous, file-mode congestion control, packet filters, socket groups, and the URI,
  bind, caller, and listener option builders. A peer asking for any of them is refused
  with libsrt's reject reason.

### Fixed

- Malformed packets, unknown extensions, and post-handshake SRT control packets no
  longer panic.
- Key material a listener can't use is refused with libsrt's reason instead of
  panicking: keys sent to a listener without a passphrase, a response in place of a
  request, or a key size other than the listener's own, which it now takes as libsrt
  does.
- Key refreshes reuse the connection's passphrase key rather than deriving it again.
- An unknown handshake extension is skipped, and a zero command or an overrunning block
  ends them, as libsrt does, rather than dropping the handshake.
- A NAK naming a huge range costs no more than the send buffer, and one spanning half
  the sequence space no longer puts unsent packets in the loss list.
- A backwards drop request no longer panics, and drop requests and too-late drops work
  across the sequence-number wrap.
- A peer's maximum packet size below 76 bytes is refused instead of looping forever.
- The listener answers inductions with keyed, stateless SYN cookies and expires sessions
  that go silent, so unanswered handshakes hold no state.
- Every access control answer ends its handshake: a conclusion without a handshake
  request is refused as rogue rather than left pending, and a verdict arriving after its
  address's session reopened no longer panics.

### Changed

- `Connect::new` takes a `StreamId`, so a stream id over 512 bytes can't be sent.
- `DuplexConnection::next_timer` takes whether the driver has room for released data, so
  a driver waiting for that room isn't woken by the message it can't take yet.
