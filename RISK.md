# Risk

`quest review` reads this file from the base branch and tiers the PR from
its diff. Changes to this file, `.github/workflows/`, and
`.github/actions/` are always high. The `## High` list adds path rules
that Quest enforces before it asks the classifier.

Every landing on `main` triggers the [release workflow](.github/workflows/release.yml).
It publishes each publishable crate version missing from crates.io, so
a version bump can reach consumers as soon as it lands.

## Tiers

Apply the highest tier that fits the change.

High changes include breaks in a published API or interoperability with
existing files, bitstreams, or peers. Also high are changes to memory-safety
invariants, including `unsafe` code and FFI contracts, or to the bounds
on resources driven by untrusted media or network input. First publishes,
version bumps that will publish, and changes to which crates or files
are packaged or published are high. So are changes to code that runs
during the publish build, including build scripts and procedural macros
introduced or changed through dependencies. Changes to what agents may
do without the maintainer, such as pushing, merging, or posting, are high.

Medium changes affect shipped behavior while preserving existing API,
format, and peer compatibility, such as compatible fixes, additive APIs,
and routine dependency or feature changes. Changes to the scope of the CI
gate and to agent instructions are at least medium. The path rules below
hold the listed instruction files and directories at high.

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
- `**/AGENTS.override.md` - takes precedence over `AGENTS.md` in Codex
- `**/CLAUDE.md` - sets instructions Claude Code follows in each directory
- `**/CLAUDE.local.md` - supplies local instructions Claude Code can load
- `.claude/` - holds instructions and skills that Claude Code can load
- `.agents/` - holds instructions and skills that Codex can load
