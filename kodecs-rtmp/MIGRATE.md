# Migrating kodecs-rtmp

## kodecs-rtmp 0.1 -> 0.2

### Server capabilities on connection acceptance

Update matches on the former unit variant
`ClientSessionEvent::ConnectionRequestAccepted` to use
`ClientSessionEvent::ConnectionRequestAccepted { .. }` if you only need to know
that the server accepted the connection. To choose a rendition for publishing,
bind `video_fourccs` and `audio_fourccs` in the match arm. Both fields are
`Option<FourCcSupport>`.

- `None` means the server advertised no capabilities for that media kind. Use
  your classic RTMP fallback.
- `Some(support)` is an explicit allow-list of codecs the server can decode or
  forward. If `support.any` is true, the server advertised a wildcard.
  Otherwise, check `support.fourccs`. An empty list without a wildcard allows
  no codecs of that kind.

The video info map takes precedence over the legacy `fourCcList`. The audio
capabilities come only from the audio info map. The `caps_ex` field contains
the server's Enhanced RTMP bitmask and defaults to zero.
