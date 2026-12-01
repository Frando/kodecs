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

## Waiting

- Maintainer: Should kodecs enable weekly Dependabot version updates for its GitHub Actions pins?
  - Enable GitHub Actions updates (Recommended) - group routine updates for review and keep the existing merge queue and approval rules.
  - Keep periodic audits - avoids bot PRs and leaves routine pin discovery to the dependency audit.
