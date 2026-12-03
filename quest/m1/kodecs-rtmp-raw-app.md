# [XS] Expose the RTMP connect app exactly as the client sent it

## Goal

`kodecs-rtmp`'s server session exposes the `connect` command's `app` without
popping a trailing `/`, so a server can tell `rtmp://host/demo//cam.hang` (app
`demo/`, as FFmpeg and librtmp split it) from `rtmp://host/demo/cam.hang` and
refuse the alias. Behavior-only change shipped in `kodecs-rtmp` 0.2.0; callers
that want the old form strip one trailing `/` themselves.

## Plan

Decided 2026-12-02 (maintainer, /quest-import): ✅ expose the app as sent,
deleting the trim (rejected: exposing the trimmed and raw app side by side,
two fields for one value; closing the issue).

- `kodecs-rtmp/src/sessions/server/mod.rs` (`handle_command_connect`,
  `app.pop()` on a trailing `/`): delete the trim and update the request's
  rustdoc to say the app is verbatim.
- Tests: a `connect` with app `demo/` surfaces `demo/`; one with `demo` is
  unchanged.
- Document the behavior change in `kodecs-rtmp/MIGRATE.md` and
  `kodecs-rtmp/CHANGELOG.md` (`[Unreleased]`). Show how to strip one trailing
  `/` in connect, publish, and play handlers that relied on the old app name.
- Check moq-dev/moq's RTMP server path with a local `[patch.crates-io]` that
  never lands; if it needs to strip or refuse the trailing `/`, file an issue
  there.
- Inherited from `rml_rtmp`
  ([moq-dev/kodecs#13](https://github.com/moq-dev/kodecs/pull/13)).

Public API: none (behavior change). Wire format: unchanged. The successful
connect `_result` can carry the verbatim app in its `description`.

## Closes

- [#72](https://github.com/moq-dev/kodecs/issues/72)

## Related

- [kodecs-rtmp 0.2.0 release](/quest/m1/kodecs-rtmp-release.md) - ships the RTMP behavior and API changes together
