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
	cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked
	cargo fmt --all --check
	cargo shear
	cargo sort --workspace --check

# Run every crate's tests, doctests included.
test:
	#!/usr/bin/env bash
	set -euo pipefail
	cargo test --workspace --all-targets --all-features --locked
	cargo test --workspace --doc --all-features --locked

# Stream kodecs-v4l's V4L2 capture and output through the kernel's vivid
# virtual camera (`sudo modprobe vivid` first); without one the tests fail.
# One thread: the tests share a vivid node, and a second stream
# configuring its queue gets EBUSY.
v4l2:
	#!/usr/bin/env bash
	set -euo pipefail
	# The crate is empty elsewhere, so the tests would pass by running none.
	[ "$(uname -s)" = Linux ] || { echo "just v4l2 needs Linux" >&2; exit 1; }
	cargo test -p kodecs-v4l --lib --locked -- --ignored --test-threads=1 tests::vivid::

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
