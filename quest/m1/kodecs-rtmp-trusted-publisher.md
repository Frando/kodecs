# [XS] crates.io trusts kodecs's release workflow for kodecs-rtmp

## Goal

`kodecs-rtmp` has a crates.io trusted publisher for `moq-dev/kodecs`, workflow
`release.yml`, and environment `publish`, so kodecs's releases can move from
`CARGO_REGISTRY_TOKEN` to OIDC.

## Plan

`kodecs-rtmp` 0.1.0 first publishes by token when its move lands, since crates.io
configures trusted publishing only for a crate that exists. moq-dev/moq's
[kodecs epic](https://github.com/moq-dev/moq/blob/main/quest/m2/kodecs/README.md)
adds one of these per moved crate.

## Waiting

- Maintainer (action): once crates.io lists `kodecs-rtmp`, add its trusted publisher
  (repository `moq-dev/kodecs`, workflow `release.yml`, environment `publish`)
  on the crate's settings page, which needs a crates.io login; verify it on the
  crate's trusted publishing settings.
