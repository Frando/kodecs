set shell := ["bash", "-euo", "pipefail", "-c"]

# List the available development commands.
default:
    @just --list

# Lint the crate, unused dependencies, rustdoc, TOML, Nix, and the quest tree.
check:
    cargo shear --locked --deny-warnings
    cargo clippy --locked --all-features --all-targets -- -D warnings
    cargo fmt --all --check
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --all-features
    taplo format --check
    nixfmt --check flake.nix nix/verus.nix
    quest check

# Run the tests.
test *args:
    cargo test --locked --all-features {{ args }}

# Run what the pre-push hook runs.
ci: check test

# Apply formatters without changing program behavior.
fix:
    cargo fmt --all
    taplo format
    nixfmt flake.nix nix/verus.nix
