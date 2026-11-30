# [XS] Add kopus's crates.io trusted publisher

## Goal

crates.io's Trusted Publishing settings for `kopus` name moq-dev/kodecs,
workflow `release.yml`, environment `publish`, so a later switch of
`release.yml` from `CARGO_REGISTRY_TOKEN` to OIDC can publish it.

## Plan

crates.io configures a trusted publisher only for a crate that exists, so this
waits for release-plz's first publish of `kopus` after
[moq-dev/kodecs#9](https://github.com/moq-dev/kodecs/pull/9) lands. Each later
crate move (k264, k265, kaapi, nvenk, k4l, ktmp) adds its own the same way.

## Waiting

- Maintainer (action): once https://crates.io/crates/kopus exists, add its trusted publisher (repository moq-dev/kodecs, workflow `release.yml`, environment `publish`) on the crate's Settings page, which needs a crates.io login. Check: the crate's Trusted Publishing section lists moq-dev/kodecs.
