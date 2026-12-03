# [L] kodecs-rtmp drops its dead API and shares one connection core between client and server

## Goal

kodecs-rtmp's sessions, messages, and handshake carry no public item nothing
constructs or reads, client and server sessions share their connection
plumbing instead of copying it, and tests decode AMF0 through the same path
production does. Breaking changes ship as one version with a `MIGRATE.md`.

## Plan

Decided 2026-12-01 (maintainer, /quest-run): ✅ trim the unused public API now, with the private simplification, as one 0.2.0 (rejected: private simplification only).

The shared connection, API removals, migration guide, and publish error correction are implemented in the claim PR. The release quest owns publication.

## Waiting

- Maintainer: Should the 0.2.0 trim also consolidate the four shared codec error variants in `ClientSessionError` and `ServerSessionError`?
  - Keep the two public error enums as implemented (Recommended) - callers can keep matching the codec errors directly, and the shared connection already preserves their origins.
  - Introduce a shared codec error - reduces duplicate declarations and requires callers to update matches for errors that can occur.

## Related

- [kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) - publishes the breaking RTMP changes together
