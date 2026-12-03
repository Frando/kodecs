# [XS] Publish kodecs-vaapi and enable its trusted publisher

## Goal

The first release is on crates.io and later releases publish through OIDC.

## Waiting

- Maintainer (action): publish `kodecs-vaapi` 0.1.0 from the landed kodecs tree with a short-lived crates.io token. Set its trusted publisher to moq-dev/kodecs, workflow `release.yml`, environment `publish`. Check the version with `cargo info kodecs-vaapi` and the publisher on the crate settings page, then remove its `release = false` entry in `.release-plz.toml`.
