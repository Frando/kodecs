# [XS] Add kodecs-h264's crates.io trusted publisher

## Goal

crates.io's Trusted Publishing settings for `kodecs-h264` name moq-dev/kodecs,
workflow `release.yml`, environment `publish`, so
[the OIDC switch](/quest/m1/release-oidc.md) can publish it without
`CARGO_REGISTRY_TOKEN`.

## Plan

crates.io configures a trusted publisher only for a crate that exists;
release-plz first-published `kodecs-h264` 0.1.0 by token, so this is ready now.
Only the crate owner's crates.io login can add it, so no agent can.

## Waiting

- Maintainer (action): add kodecs-h264's trusted publisher (repository moq-dev/kodecs, workflow `release.yml`, environment `publish`) on https://crates.io/crates/kodecs-h264/settings, which needs a crates.io login. Check: the crate's Trusted Publishing section lists moq-dev/kodecs.
