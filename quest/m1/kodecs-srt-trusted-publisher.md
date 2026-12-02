# [XS] kodecs-srt is on crates.io and released by kodecs's workflow

## Goal

`kodecs-srt` 0.1.0 is on crates.io, it has a crates.io trusted publisher for
`moq-dev/kodecs`, workflow `release.yml`, and environment `publish`, and
`.release-plz.toml` no longer skips it, so later versions publish through
`Release` via OIDC.

## Plan

Per moq-dev/moq's 2026-12-01 decision for new kodecs crates (its
`quest/m2/kodecs/README.md`), the first version is the maintainer's manual
publish, never `Release`: trusted publishing can't create a crate, so the crate
lands with `release = false` in `.release-plz.toml`. moq-dev/moq's `moq-srt`
switches from its git pin to the published version once `cargo info kodecs-srt`
finds it.

## Waiting

- Maintainer (action): from the landed kodecs tree, run
  `cargo publish -p kodecs-srt` with a short-lived crates.io token, then add the
  trusted publisher (repository `moq-dev/kodecs`, workflow `release.yml`,
  environment `publish`) on the crate's Settings page. Both need a crates.io
  login. An agent then removes the `kodecs-srt` entry from `.release-plz.toml`.
