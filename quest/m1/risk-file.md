# [S] Write kodecs's RISK.md

## Goal

`quest review` tiers each kodecs PR from a committed `RISK.md` rather than from the classifier's reading of the diff alone, and every change to agent instructions (`AGENTS.md`, `.claude/`, `.agents/`) rates at least medium.

## Plan

kodecs has no `RISK.md`, so every review record says "risk file none", and nothing keeps a change to `AGENTS.md` or the vendored skills from rating low (found by the instructions audit, https://github.com/moq-dev/kodecs/pull/28).

Start from moq-dev/moq's `RISK.md` and adapt it to how kodecs ships. Each landing on `main` publishes every crate version crates.io lacks, with no release cut between, so a version bump publishes as it lands. Only `## High` floors a path mechanically, and it floors it at high; a medium floor is prose the classifier reads. Propose the tiers, the `## High` list, and which of the two holds `AGENTS.md`, `.claude/`, and `.agents/` in the PR for the maintainer to settle at its pick.
