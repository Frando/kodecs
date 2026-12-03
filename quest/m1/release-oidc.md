# [XS] Retire kodecs's long-lived crates.io token

## Goal

After `.github/workflows/release.yml` publishes through crates.io Trusted
Publishing, `CARGO_REGISTRY_TOKEN` is deleted from the `publish` environment and
revoked on crates.io, so no long-lived crates.io credential remains. Does not
change `moq-dev/moq`'s `release-rs.yml`.

## Plan

The workflow switch (job-level `id-token: write`, no `CARGO_REGISTRY_TOKEN` in
its `env`) and the `.release-plz.toml` first-publish comment landed in
[moq-dev/kodecs#94](https://github.com/moq-dev/kodecs/pull/94). `moq-dev/moq`'s
`quest/m3/release-rs-oidc.md` plans the same switch for `moq`'s
`release-rs.yml`.

## Waiting

- Maintainer (action): once a `Release` run on main publishes a crate version
  (its `Release` step logs the upload and crates.io lists the new version),
  delete the `CARGO_REGISTRY_TOKEN` secret from the `publish` environment
  (Settings → Environments → publish → Environment secrets) and revoke the
  token on https://crates.io/settings/tokens. Verify with
  `gh api repos/moq-dev/kodecs/environments/publish/secrets --jq '.secrets[].name'`
  no longer listing it, and the token shown as revoked or gone on crates.io.

## Closes

- [#69](https://github.com/moq-dev/kodecs/issues/69)
