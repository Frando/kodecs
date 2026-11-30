#!/usr/bin/env just --justfile

export RUST_BACKTRACE := "1"

# libFuzzer needs a nightly toolchain and sanitizer flags, so only `just fuzz` builds the harnesses.
no_fuzz := "--exclude ktmp-fuzz"

# List the available recipes.
default:
	just --list

# Lint, format-check, and compile every crate.
check:
	#!/usr/bin/env bash
	set -euo pipefail
	quest check
	cargo clippy --workspace {{ no_fuzz }} --all-targets --all-features --locked -- -D warnings
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace {{ no_fuzz }} --no-deps --all-features --locked
	cargo fmt --all --check
	cargo shear
	cargo sort --workspace --check

# Run every crate's tests, doctests included.
test:
	#!/usr/bin/env bash
	set -euo pipefail
	cargo test --workspace {{ no_fuzz }} --all-targets --all-features --locked
	cargo test --workspace {{ no_fuzz }} --doc --all-features --locked

# The gate the merge queue runs (queue-build.yml); run it before pushing.
ci: check test

# Fix what the checks can fix themselves.
fix:
	cargo clippy --fix --allow-staged --allow-dirty --workspace {{ no_fuzz }} --all-targets --all-features
	cargo shear --fix
	cargo sort --workspace
	cargo fmt --all

# Publish every version crates.io lacks, then open or refresh the release PR (release.yml).
release:
	release-plz release --git-token "$GITHUB_TOKEN"
	release-plz release-pr --git-token "$GITHUB_TOKEN"

# Fuzz a target of any <crate>/fuzz/ by name: `just fuzz amf0 -- -max_total_time=300`.
# `just fuzz --minimize amf0` shrinks its corpus instead. Needs cargo-fuzz and a nightly
# toolchain; `just test` replays each crate's committed regressions on stable instead.
[positional-arguments]
fuzz *args:
	#!/usr/bin/env bash
	set -euo pipefail
	action=run
	if [[ ${1:-} == --minimize ]]; then
		action=cmin
		shift
	fi
	target=${1:?usage: just fuzz [--minimize] TARGET [ARGS...]}
	shift

	shopt -s nullglob
	shims=(./*/fuzz/fuzz_targets/"$target".rs)
	shopt -u nullglob
	if [[ ${#shims[@]} -ne 1 ]]; then
		echo "expected one fuzz target named $target, found ${#shims[@]}: ${shims[*]}" >&2
		exit 1
	fi
	crate=$(basename "$(dirname "$(dirname "$(dirname "${shims[0]}")")")")
	dir=$crate/fuzz

	if [[ "$action" == run ]]; then
		# Regenerate the seeds, so the corpus follows the code rather than a stale run.
		cargo run --locked -q -p "$crate" --features fuzz --example fuzz-seeds -- "$dir"/seeds
	fi
	mkdir -p "$dir"/corpus/"$target"

	# Nightly by PATH rather than `cargo +nightly`: the dev shell's cargo comes before the
	# rustup shim, and cargo-fuzz shells out to a bare `cargo` and `rustc`, which both must
	# be nightly for the sanitizer flags.
	sysroot=$(rustup run nightly rustc --print sysroot)
	export PATH="$sysroot/bin:$PATH"
	# Fat LTO drops sanitizer-coverage globals ASan references; keep symbols for reports.
	export CARGO_PROFILE_RELEASE_LTO=false
	export CARGO_PROFILE_RELEASE_STRIP=none

	# libFuzzer writes what it discovers to the first corpus directory, so the generated
	# seeds go second and stay read-only.
	corpora=("$dir"/corpus/"$target")
	if [[ "$action" == run ]]; then
		corpora+=("$dir"/seeds/"$target")
	fi
	cargo fuzz "$action" --fuzz-dir "$dir" "$target" "${corpora[@]}" "$@"
