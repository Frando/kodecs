# [S] Fuzz from the dev shell

## Goal

`nix develop --command just fuzz <target>` fuzzes on any host with Nix, with no rustup or global cargo-fuzz install, and the nightly Fuzz workflow runs the same toolchain.

## Plan

`just fuzz` finds nightly Rust through `rustup run nightly` and needs `cargo-fuzz` on PATH. The dev shell provides neither and our hosts have no rustup, so the recipe exits 127 locally. About seven agent sessions improvised their own `nix shell` of rust-overlay's nightly and nixpkgs's cargo-fuzz instead (found by the instructions audit, https://github.com/moq-dev/kodecs/pull/28).

Agent: add a second flake shell, `devShells.fuzz`, with a date-pinned rust-overlay nightly and `pkgs.cargo-fuzz`, and have `just fuzz` run its cargo through it, so the default shell and the merge queue's gate stay on the pinned stable toolchain (two toolchains on one PATH would shadow each other). Pinning the nightly keeps an upstream nightly regression from failing a run nothing changed. `fuzz.yml` then drops `dtolnay/rust-toolchain` and `cargo install cargo-fuzz`; the cost audit (https://github.com/moq-dev/kodecs/pull/25) rejected that swap on cost alone, but here the reason is that the recipe cannot run locally at all. Update the justfile comment and each `<crate>/fuzz/README.md` that names rustup or runs `cargo +nightly`.
