# [M] Document the kodecs-rtmp public API

## Goal

Describe each public export in kodecs-rtmp, including what events and errors
mean for a session caller. The existing `just check` catches new undocumented
exports through rustdoc.

## Plan

The docs audit found 150 missing-docs warnings on the handwritten API. Start
with `RUSTDOCFLAGS="--force-warn missing_docs" cargo doc -p kodecs-rtmp --no-deps
--all-features --locked` in the Nix dev shell. Inventory the exports again after
the API changes proposed by the [code audit](https://github.com/moq-dev/kodecs/pull/23),
then enable `missing_docs` for the remaining API.

## Required

- [m1](/quest/m1/README.md) - document the API after the current cleanup lands
