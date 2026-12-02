# [S] Publish kodecs crates through crates.io Trusted Publishing

## Goal

`.github/workflows/release.yml` publishes through crates.io Trusted Publishing:
the `release` job gets `id-token: write` and `release-plz` exchanges the GitHub
OIDC token itself. `CARGO_REGISTRY_TOKEN` is removed from the workflow and the
`publish` environment and revoked on crates.io, so no long-lived crates.io
credential remains. A comment in `.release-plz.toml` documents the new-crate
`release = false` first-publish flow so it outlives this quest. Does not change
`moq-dev/moq`'s `release-rs.yml`.

## Plan

Decided 2026-12-02 (maintainer, /quest-import): ✅ require
`kodecs-h265-trusted-publisher.md` first so `kodecs-h265`'s first publish uses
the existing token before switching `release.yml` to OIDC (rejected: switching
immediately with `release = false` and a manual short-lived-token publish for
`kodecs-h265`).

Decided 2026-12-02 (maintainer,
[moq-dev/kodecs#22](https://github.com/moq-dev/kodecs/pull/22#issuecomment-7320903051)):
✅ keep the new-crate `release = false` first-publish step in `.release-plz.toml`.

- All five previously published crates (`kodecs-h264`, `kodecs-nvenc`,
  `kodecs-opus`, `kodecs-rtmp`, `kodecs-v4l`) had their trusted publisher
  (`moq-dev/kodecs`, `release.yml`, environment `publish`) added and verified
  on 2026-12-01 ([PR #22](https://github.com/moq-dev/kodecs/pull/22#issuecomment-7318375578)).
  Before switching the workflow, verify the trusted publisher for every crate
  `release-plz` will publish, including `kodecs-h265` and any crate added since.
- Trusted Publishing cannot perform a crate's first publish. Once the token is
  gone, any new crate lands with a `[[package]]` entry setting `release = false`
  in `.release-plz.toml` so `release-plz` skips it while `just release` still
  reaches `release-pr` (`Cargo.toml`'s `publish = false` would also block the
  manual publish). The maintainer then publishes its first version by hand from
  the landed tree with a short-lived token, adds its trusted publisher, and
  removes the entry. Document this in a comment in `.release-plz.toml`.
- `release-plz`'s native OIDC exchange needs no separate authentication Action.
  The workflow's top-level `permissions` is `contents: read`; add a job-level
  block with `id-token: write` and `contents: read` (the GitHub App token
  already carries `release-plz`'s write access).
- Remove `CARGO_REGISTRY_TOKEN` from `.github/workflows/release.yml`'s `env` in
  the same change, so the first `Release` run that publishes a version can
  succeed only through OIDC. After that OIDC publish succeeds, delete the
  `publish` environment's `CARGO_REGISTRY_TOKEN` secret and revoke the token on
  crates.io (a `Maintainer (action):` step needing the crates.io login).
- `moq-dev/moq`'s `quest/m3/release-rs-oidc.md` plans the same switch for
  `moq`'s `release-rs.yml`.

## Required

- [kodecs-h265 trusted publisher](/quest/m1/kodecs-h265-trusted-publisher.md) - `kodecs-h265` must have its first publish and trusted publisher configured before removing `CARGO_REGISTRY_TOKEN`

## Closes

- [#69](https://github.com/moq-dev/kodecs/issues/69)
