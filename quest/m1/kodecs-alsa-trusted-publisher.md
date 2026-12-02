# [XS] crates.io trusts kodecs's release workflow for kodecs-alsa

## Goal

`kodecs-alsa` has a crates.io trusted publisher for `moq-dev/kodecs`, workflow
`release.yml`, and environment `publish`, so kodecs's releases can publish it
via OIDC rather than `CARGO_REGISTRY_TOKEN`.

## Plan

`kodecs-alsa` 0.1.0 first publishes by token after its crate lands and kodecs's
publish hold lifts, since crates.io configures trusted publishing only for a
crate that already exists.

## Waiting

- Maintainer (action): once https://crates.io/crates/kodecs-alsa exists, add its
  trusted publisher (repository `moq-dev/kodecs`, workflow `release.yml`,
  environment `publish`) on the crate's Settings page, which needs a crates.io
  login; verify it on the crate's Trusted Publishing settings.

## Required

- [Add kodecs-alsa with runtime dlopen of libasound](/quest/m1/kodecs-alsa.md) - crate must land and publish first
