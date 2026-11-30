#!/usr/bin/env just --justfile

export RUST_BACKTRACE := "1"

# List the available recipes.
default:
	just --list

# Lint, format-check, and compile every crate.
check:
	#!/usr/bin/env bash
	set -euo pipefail
	quest check
	# Cargo rejects a workspace without members. The first crate's move deletes this line.
	ls ./*/Cargo.toml > /dev/null 2>&1 || { echo "no crates yet: skipping the Cargo checks"; exit 0; }
	cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked
	cargo fmt --all --check
	cargo shear
	cargo sort --workspace --check

# Run every crate's tests, doctests included.
test:
	#!/usr/bin/env bash
	set -euo pipefail
	# Cargo rejects a workspace without members. The first crate's move deletes this line.
	ls ./*/Cargo.toml > /dev/null 2>&1 || { echo "no crates yet: skipping the tests"; exit 0; }
	cargo test --workspace --all-targets --all-features --locked
	cargo test --workspace --doc --all-features --locked

# The gate the merge queue runs (queue-build.yml); run it before pushing.
ci: check test

# Fix what the checks can fix themselves.
fix:
	cargo clippy --fix --allow-staged --allow-dirty --workspace --all-targets --all-features
	cargo shear --fix
	cargo sort --workspace
	cargo fmt --all

# Publish every version crates.io lacks, then open or refresh the release PR (release.yml).
release:
	release-plz release --git-token "$GITHUB_TOKEN"
	release-plz release-pr --git-token "$GITHUB_TOKEN"
