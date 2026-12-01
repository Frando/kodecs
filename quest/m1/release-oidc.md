# [S] kodecs publishes to crates.io by trusted publishing, not a token

## Goal

`release.yml` publishes through crates.io Trusted Publishing: the `release` job
gets `id-token: write` and release-plz exchanges the GitHub OIDC token itself.
`CARGO_REGISTRY_TOKEN` is removed from the `publish` environment and revoked
on crates.io, so no long-lived crates.io credential remains.
`AGENTS.md`'s new-crate line also requires the crate's `[[package]]`
`release = false` entry in `.release-plz.toml` until its manual first publish
and trusted publisher, whose quest removes the entry after configuring the
publisher, so the rule outlives this quest.

## Plan

- All five crates have their trusted publisher (moq-dev/kodecs, `release.yml`,
  environment `publish`), added and verified on each crate's settings page on
  2026-12-01 (https://github.com/moq-dev/kodecs/pull/22#issuecomment-7318375578).
  Re-check each settings page before revoking the token.
- Trusted Publishing cannot do a crate's first publish. Once the token is gone,
  a crate added to the workspace lands with a `[[package]]` entry setting
  `release = false` in `.release-plz.toml`, so release-plz skips it and
  `just release` still reaches `release-pr` (Cargo.toml's `publish = false`
  would also block the manual publish). The maintainer then publishes its first version by hand
  from the landed tree with a short-lived token, and its trusted-publisher
  quest adds the trusted publisher and removes the entry.
- release-plz's native OIDC exchange needs no separate authentication
  Action. The workflow's `permissions` is `contents: read`; add a job-level
  block with `id-token: write` and `contents: read` (the GitHub App token
  already carries release-plz's write access).
- Remove `CARGO_REGISTRY_TOKEN` from the workflow's env in the same change, so
  the first `Release` run that publishes a version can succeed only through
  OIDC. After it does, delete the `publish` environment's secret and revoke the
  token on crates.io (a `Maintainer (action):` step, needing the crates.io
  login).
- moq-dev/moq's `quest/m3/release-rs-oidc.md` plans the same switch for moq's
  `release-rs.yml`.

## Waiting

- moq-dev/moq: until moq-dev/moq's `quest/m2/kodecs/README.md` says a moved crate's first publish is the maintainer's manual publish, not the `Release` workflow, and that moq's dependency bump waits for it. Removing the token before that lands stalls the next move (kodecs-h265, kodecs-vaapi). Check the file on moq-dev/moq's `main`.
