# [XS] Add kodecs-nvenc's crates.io trusted publisher

## Goal

crates.io's Trusted Publishing settings for `kodecs-nvenc` name moq-dev/kodecs,
workflow `release.yml`, environment `publish`, so
[the OIDC switch](/quest/m1/release-oidc.md) can publish it without
`CARGO_REGISTRY_TOKEN`.

## Plan

crates.io configures a trusted publisher only for a crate that exists;
release-plz first-published `kodecs-nvenc` 0.1.0 by token, so this is ready now.
Only the crate owner's crates.io login can add it, so no agent can.

## Waiting

- Maintainer (action): add kodecs-nvenc's trusted publisher (repository moq-dev/kodecs, workflow `release.yml`, environment `publish`) on https://crates.io/crates/kodecs-nvenc/settings, which needs a crates.io login. Check: the crate's Trusted Publishing section lists moq-dev/kodecs.
