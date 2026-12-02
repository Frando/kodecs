# [XS] Release kodecs-rtmp 0.2.0 once all three breaking quests land

## Goal

`kodecs-rtmp` 0.2.0 is published on crates.io containing the API trim,
caller-supplied elapsed time (no `kio` dependency), and server Enhanced RTMP
capability advertisement in one breaking release, unblocking `moq-dev/moq`'s
`no-cargo-patch` quest and [moq-dev/moq#10312](https://github.com/moq-dev/moq/issues/10312).

## Plan

Open release-plz PR [moq-dev/kodecs#31](https://github.com/moq-dev/kodecs/pull/31)
already stages a `kodecs-rtmp` `0.1.0 -> 0.2.0` bump for earlier breaking
changes on `main`. Hold merging that `kodecs-rtmp` `0.2.0` bump until all three
required quests land on `main` (release-plz refreshes the release PR on each
landing). Once all three have landed:

- Verify `kodecs-rtmp/MIGRATE.md` and `kodecs-rtmp/CHANGELOG.md` cover every
  breaking change since `0.1.0`.
- Merge the refreshed release-plz PR so `release.yml` publishes `kodecs-rtmp`
  `0.2.0`.
- Confirm `cargo info kodecs-rtmp` shows `0.2.0` with no `kio` dependency.

Public API: publishes the breaking `kodecs-rtmp` 0.2.0 release assembled by its
three prerequisite quests. Wire: none.

## Required

- [kodecs-rtmp trim](/quest/m1/kodecs-rtmp-trim.md) - dead API removal and shared connection plumbing
- [kodecs-rtmp caller-supplied time](/quest/m1/kodecs-rtmp-time.md) - drops `kio` and takes caller `elapsed: Duration`
- [kodecs-rtmp client capabilities](/quest/m1/kodecs-rtmp-client-caps.md) - exposes server Enhanced RTMP capabilities on `ConnectionRequestAccepted`
