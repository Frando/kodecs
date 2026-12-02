# Risk

`quest review` reads this file from the base branch and tiers the PR from
its diff. Changes to this file, `.github/workflows/`, and
`.github/actions/` are always high. The `## High` list adds path rules
that Quest enforces before it asks the classifier.

Every landing on `main` triggers the [release workflow](.github/workflows/release.yml).
It publishes each publishable crate version missing from crates.io, so
a version bump can reach consumers as soon as it lands.

## Tiers

High changes can break a published API or interoperability with existing
files, bitstreams, or peers. Also high are changes to memory-safety
invariants, including `unsafe` code and FFI contracts, or to the bounds
on resources driven by untrusted media or network input. Treat first
publishes, version bumps that will publish, and changes to what gets
packaged or published as high. Changes to what agents may do without the
maintainer, such as pushing, merging, or posting, are high.

Medium changes affect shipped behavior while preserving existing API,
format, and peer compatibility, such as compatible fixes, additive APIs,
and dependency or feature changes. Changes to what CI checks and to agent
instructions are at least medium. The path rules below raise instruction
changes to high.

Low changes affect only documentation, examples, benchmarks, or tests
and leave shipped behavior and review, CI, and release controls intact.
Quest also floors additions and edits to quest plans at medium.

## High

- `.release-plz.toml` - controls what release-plz versions and publishes
- `justfile` - the release job runs its recipe with publish credentials
- `flake.nix` - defines the environment and shell hook the release job runs with publish credentials
- `flake.lock` - pins inputs that provide the release shell and its tools
- `rust-toolchain.toml` - selects the Rust and Cargo toolchain used for publishing
- `**/AGENTS.md` - sets the instructions agents follow in each directory
- `.claude/` - holds instructions and skills that Claude Code can load
- `.agents/` - holds instructions and skills that Codex can load
