# [XS] kodecs-rtmp has every upstream rml fix it needs

## Goal

kodecs-rtmp carries every fix
[KallDrexx/rust-media-libs](https://github.com/KallDrexx/rust-media-libs) has
landed in rml_rtmp and rml_amf0 since the last check, each ported with its test
or recorded as not applying, and the crate doc's `Upstream` section in
`kodecs-rtmp/src/lib.rs` names the newest upstream commit checked.

## Plan

Moved from moq-dev/moq's vendor sync (2026-11-30), with the crate. Each run:

- Compare upstream's default branch, plus its security advisories (the
  repository's, the GitHub Advisory Database for both crate names, and RustSec),
  against the last checked commit.
- Port an XS security or correctness fix with its regression test in the run's
  PR, or record why it does not apply. Plan anything larger with `/quest-plan`
  as a follow-up. Skip dependency bumps.
- Record the newest commit checked in the crate doc's `Upstream` section, then
  re-create this quest with a `Scheduled` date about two months out.

Last checked (2026-10-31): upstream `master` through
[`953fc41d`](https://github.com/KallDrexx/rust-media-libs/commit/953fc41df2369d64e9c677369c706da797592e49)
(2023-05-31), with every commit's disposition in the crate doc and no published
advisories for rml_rtmp or rml_amf0. Upstream has been dormant since that
commit, so a run usually only re-checks commits and advisories. Kept because
RTMP parses untrusted network input and cargo-deny cannot see an advisory
against a fork.

## Scheduled

- 2027-01-15 - about one moq release cycle after the last check
