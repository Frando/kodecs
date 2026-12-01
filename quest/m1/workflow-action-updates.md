# [XS] Propose workflow action pin updates automatically

## Goal

GitHub Actions with newer supported releases get a reviewable update through
the repository's normal PR and merge queue. Updates retain immutable SHA pins.

## Plan

The first dependency audit found stale pins in the merge-queue cache action,
hosted Nix installer and nightly Rust installer. Dependabot security updates
are enabled at the repository level. Check proposed diffs and whether they
can pass the existing contributor review and queue rules before adopting
scheduled GitHub Actions version updates.

Decided 2026-12-01 (maintainer, /quest-run): ✅ grouped weekly Dependabot updates for GitHub Actions (rejected: periodic audit only)
