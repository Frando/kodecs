# [S] kodecs publishes to crates.io by trusted publishing, not a token

## Goal

`release.yml` publishes through crates.io Trusted Publishing: the `Plz` job
gets `id-token: write` and release-plz exchanges the GitHub OIDC token itself.
`CARGO_REGISTRY_TOKEN` is removed from the `publish` environment and revoked
on crates.io, so no long-lived crates.io credential remains.

## Plan

- All five crates have their trusted publisher (moq-dev/kodecs, `release.yml`,
  environment `publish`), added and verified on 2026-12-01. A crate added later
  first-publishes by a token the maintainer supplies once, then gets its own
  trusted-publisher quest before its next publish, which fails without one.
- release-plz's native OIDC exchange needs no separate authentication
  Action. The workflow's `permissions` is `contents: read`; add a job-level
  block with `id-token: write` and `contents: read` (the GitHub App token
  already carries release-plz's write access).
- Verify on the first `Release` run that publishes a version, then revoke the
  token (a `Maintainer (action):` step, needing the crates.io login).
- moq-dev/moq's `quest/m3/release-rs-oidc.md` plans the same switch for moq's
  `release-rs.yml`.
