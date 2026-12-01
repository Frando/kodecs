# [M] Document the kodecs-v4l public API

## Goal

Describe the handwritten Video4Linux 2 API, including stream and buffer
ownership and the safety contract of raw calls. The existing `just check`
catches new undocumented exports through rustdoc.

## Plan

The docs audit found 192 missing-docs warnings outside `src/sys`. Take a fresh
inventory on Linux using `RUSTDOCFLAGS="--force-warn missing_docs" cargo doc -p
kodecs-v4l --no-deps --all-features --locked` in the Nix dev shell. Enable
`missing_docs` for the handwritten API after the scope of the
[code audit's](https://github.com/moq-dev/kodecs/pull/23) V4L2 cleanup is settled.
Keep the lint exception for generated bindings at the binding module.

## Required

- [m1](/quest/m1/README.md) - document the API after the current cleanup lands
