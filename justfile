#!/usr/bin/env just --justfile

export RUST_BACKTRACE := "1"

# The conformance archives (flake.nix's h264-conformance) for the recipes whose tests and
# benches read them, built or substituted on first use; set it to use another copy. Assigned
# before the export, so a failed fetch stops the recipe under `set -e`.
conformance := 'KODECS_H264_CONFORMANCE="${KODECS_H264_CONFORMANCE:-$(nix build --no-link --print-out-paths .#h264-conformance)}"; export KODECS_H264_CONFORMANCE'

# List the available recipes.
default:
	just --list

# Lint, format-check, and compile every crate but kodecs-h264-reference (`just reference`).
check:
	#!/usr/bin/env bash
	set -euo pipefail
	quest check
	# Doc examples compile, and run unless they need hardware (`no_run`); an ignored one drifts unseen.
	# grep exits 1 on no match; 0 is a match and 2 an error, and both fail.
	found=0
	grep -rnE --include='*.rs' '```[a-z_,[:space:]]*ignore' kodecs-*/ || found=$?
	if [ "$found" -ne 1 ]; then
		echo 'use no_run, not ignore, for a doc example that cannot run here' >&2
		exit 1
	fi
	# No --workspace: the default members leave out kodecs-h264-reference.
	cargo clippy --all-targets --all-features --locked -- -D warnings
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features --locked
	cargo fmt --all --check
	cargo shear
	cargo sort --workspace --check

# Run every crate's tests, doctests included, but kodecs-h264-reference's (`just reference`).
test:
	#!/usr/bin/env bash
	set -euo pipefail
	{{conformance}}
	cargo test --all-targets --all-features --locked
	cargo test --doc --all-features --locked

# Lint and test kodecs-h264-reference, which builds OpenH264 and binds libavcodec, so the merge
# queue leaves it to this recipe and the nightly: it checks both against the conformance
# streams and replays the differential fuzz target's corpus.
reference:
	#!/usr/bin/env bash
	set -euo pipefail
	{{conformance}}
	cargo clippy -p kodecs-h264-reference --all-targets --locked -- -D warnings
	RUSTDOCFLAGS="-D warnings" cargo doc -p kodecs-h264-reference --no-deps --locked
	cargo test -p kodecs-h264-reference --all-targets --locked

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

# Time the default members' bench targets with swole, on one core: `just bench` alone,
# `just bench <commit>` beside that commit's, printing each change. Pass swole's options after
# the commit, and Cargo's after `--`. OpenH264's and FFmpeg's are `just bench-reference`'s.
[positional-arguments]
bench *args:
	swole bench "$@"

# Time kodecs-h264-reference's OpenH264 and FFmpeg decoders like `just bench`, which leaves them
# out because they read the conformance archives: `just bench-reference [commit] [swole options]`.
[positional-arguments]
bench-reference *args:
	#!/usr/bin/env bash
	set -euo pipefail
	for arg in "$@"; do
		if [[ $arg == -- ]]; then
			echo 'just bench-reference selects its own Cargo packages; it takes no `--`' >&2
			exit 1
		fi
	done
	{{conformance}}
	swole bench "$@" -- -p kodecs-h264-reference

# Prove kodecs-h264-spike's parsers and kernel contracts with Verus, in the flake's .#verus
# shell, whose pinned toolchain the default shell leaves out. Verus releases only for Linux,
# so elsewhere this skips, saying so, and the merge queue proves it.
verify:
	#!/usr/bin/env bash
	set -euo pipefail
	if [ "$(uname -s)" != Linux ]; then
		echo "just verify: skipped, as Verus runs only on Linux; the merge queue runs it" >&2
		exit 0
	fi
	nix develop .#verus --command cargo verus verify --locked -p kodecs-h264-spike \
		--target-dir "${CARGO_TARGET_DIR:-target}/verus"

# The gate the merge queue runs (queue-build.yml); run it before pushing.
ci: check test verify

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

	if [[ "$action" == run && -f $crate/examples/fuzz-seeds.rs ]]; then
		# Regenerate the seeds, so the corpus follows the code rather than a stale run.
		cargo run --locked -q -p "$crate" --features fuzz --example fuzz-seeds -- "$dir"/seeds
	fi
	mkdir -p "$dir"/corpus/"$target"

	# Nightly by PATH rather than `cargo +nightly`: the dev shell's cargo comes before the
	# rustup shim, and cargo-fuzz shells out to a bare `cargo` and `rustc`, which both must
	# be nightly for the sanitizer flags.
	sysroot=$(rustup run nightly rustc --print sysroot)
	if command -v cygpath > /dev/null; then
		# Windows: PATH needs the POSIX form, and MSVC links libFuzzer only against Visual
		# Studio's AddressSanitizer runtime, even with `-s none`.
		sysroot=$(cygpath -u "$sysroot")
		# vswhere's documented fixed location; folder 42 is Program Files (x86), even under WOW64.
		vswhere="$(cygpath -F 42)/Microsoft Visual Studio/Installer/vswhere.exe"
		[[ -x $vswhere ]] || { echo "just fuzz needs Visual Studio, but $vswhere is missing" >&2; exit 1; }
		vs=$("$vswhere" -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.ASAN -property installationPath)
		if [[ -z $vs ]]; then
			echo "just fuzz needs Visual Studio's C++ AddressSanitizer component (Microsoft.VisualStudio.Component.VC.ASAN)" >&2
			exit 1
		fi
		# The fuzzer loads the ASan runtime DLL, which only a Developer prompt puts on PATH.
		vs=$(cygpath -u "$vs")
		msvc=$(tr -d '[:space:]' < "$vs/VC/Auxiliary/Build/Microsoft.VCToolsVersion.default.txt")
		export PATH="$vs/VC/Tools/MSVC/$msvc/bin/Hostx64/x64:$PATH"
	fi
	export PATH="$sysroot/bin:$PATH"
	# Fat LTO drops sanitizer-coverage globals ASan references; keep symbols for reports.
	export CARGO_PROFILE_RELEASE_LTO=false
	export CARGO_PROFILE_RELEASE_STRIP=none

	# libFuzzer writes what it discovers to the first corpus directory, so the generated
	# seeds and test data after it stay read-only.
	corpora=("$dir"/corpus/"$target")
	if [[ "$action" == run && -d $dir/seeds/$target ]]; then
		corpora+=("$dir"/seeds/"$target")
	fi
	# A crate's checked-in test streams seed it too, so a cold cache starts from valid input.
	if [[ "$action" == run && -d $crate/tests/data ]]; then
		corpora+=("$crate"/tests/data)
	fi
	cargo fuzz "$action" --fuzz-dir "$dir" "$target" "${corpora[@]}" "$@"
