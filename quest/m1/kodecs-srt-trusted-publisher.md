# [XS] crates.io trusts kodecs's release workflow for kodecs-srt

## Goal

`kodecs-srt` has a crates.io trusted publisher for `moq-dev/kodecs`, workflow
`release.yml`, and environment `publish`, so kodecs's releases can move from
`CARGO_REGISTRY_TOKEN` to OIDC.

## Plan

`kodecs-srt` 0.1.0 first publishes by token when the fork lands, since crates.io
configures trusted publishing only for a crate that exists. moq-dev/moq's
[SRT fork quest](https://github.com/moq-dev/moq/blob/main/quest/m3/srt-fork.md)
switches `moq-srt` to it once it is published.

## Waiting

- Maintainer (action): once crates.io lists `kodecs-srt`, add its trusted publisher
  (repository `moq-dev/kodecs`, workflow `release.yml`, environment `publish`)
  on the crate's settings page, which needs a crates.io login; verify it on the
  crate's trusted publishing settings.
