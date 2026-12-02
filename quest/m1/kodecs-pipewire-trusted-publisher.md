# [XS] crates.io trusts kodecs's release workflow for kodecs-pipewire

## Goal

`kodecs-pipewire` has a crates.io trusted publisher for `moq-dev/kodecs`,
workflow `release.yml`, and environment `publish`, so kodecs's releases can
publish it via OIDC rather than `CARGO_REGISTRY_TOKEN`.

## Plan

`kodecs-pipewire` 0.1.0 first publishes by token after its epic lands and
kodecs's publish hold lifts, since crates.io configures trusted publishing only
for a crate that already exists.

## Waiting

- Maintainer (action): once https://crates.io/crates/kodecs-pipewire exists,
  add its trusted publisher (repository `moq-dev/kodecs`, workflow
  `release.yml`, environment `publish`) on the crate's Settings page, which
  needs a crates.io login; verify it on the crate's Trusted Publishing settings.

## Required

- [Runtime-loaded PipeWire crate (kodecs-pipewire)](/quest/m1/kodecs-pipewire/README.md) - crate must land and publish first
