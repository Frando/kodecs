# [XS] Add kodecs-h265's crates.io trusted publisher

## Goal

crates.io's Trusted Publishing settings for `kodecs-h265` name moq-dev/kodecs,
workflow `release.yml`, environment `publish`, so a later switch of
`release.yml` from `CARGO_REGISTRY_TOKEN` to OIDC can publish it.

## Plan

crates.io configures a trusted publisher only for a crate that exists, so this
waits for release-plz's first publish of `kodecs-h265`, which landing the crate
triggers.

## Waiting

- Maintainer (action): once https://crates.io/crates/kodecs-h265 exists, add its trusted publisher (repository moq-dev/kodecs, workflow `release.yml`, environment `publish`) on the crate's Settings page, which needs a crates.io login. Check: the crate's Trusted Publishing section lists moq-dev/kodecs.
