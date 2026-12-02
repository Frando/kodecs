# Migrating kodecs-rtmp

## kodecs-rtmp 0.1 -> 0.2

### Caller-supplied session time

Record a monotonic time origin when you create each session. Pass the elapsed
`std::time::Duration` from that origin as the final argument on the calls below.
The origin corresponds to `Duration::ZERO`, which is the timestamp of the
initial packets from `ServerSession::new`. Elapsed time must never decrease
between calls on the same session. RTMP chunk headers encode wrapping deltas
from the previous header timestamp. The session converts elapsed time to whole
milliseconds modulo 2^32.

| Session | Calls with the new final argument |
| --- | --- |
| `ClientSession` | `handle_input(bytes, elapsed)`, `request_connection(app_name, elapsed)`, `request_playback(stream_key, elapsed)`, `request_publishing(stream_key, publish_type, elapsed)`, `stop_playback(elapsed)`, `stop_publishing(elapsed)`, `send_ping_request(elapsed)`, `publish_metadata(metadata, elapsed)` |
| `ServerSession` | `handle_input(bytes, elapsed)`, `accept_request(request_id, elapsed)`, `reject_request(request_id, code, description, elapsed)`, `send_metadata(stream_id, metadata, elapsed)`, `send_ping_request(elapsed)`, `finish_playing(stream_id, elapsed)` |

When feeding a received ping into `handle_input`, pass the local session's
elapsed time. The reply uses that time for the RTMP header and echoes the
peer's timestamp in the ping payload.

Media and raw data methods that take an `RtmpTimestamp` still use the timestamp
you pass them. The crate has removed its `kio` dependency. Applications that
use simulated time can pass elapsed durations from their own clock, including
`kio::clock` if they already use it.
