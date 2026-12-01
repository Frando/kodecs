# [S] Native Windows is a first-class development platform

## Goal

`just ci` passes natively on Windows (MSVC Rust, Git Bash, no Nix or WSL), and
a Windows leg in the Nightly workflow on GitHub's hosted runners signals when
it breaks. The merge queue keeps gating on Linux only.

## Plan

Settled 2026-12-01 in /quest-run:

- ✅ Scope: `just ci` passes natively on Windows, plus a Windows leg in the
  Nightly workflow on GitHub's hosted runners as the breakage signal
  (rejected: a local gate only, with no signal; gating the merge queue on
  Windows, which reverses kixel-ai/dotfiles' 2026-11-30 decision that no
  `main` queue waits on Windows).
- ✅ Tools: the Windows PC gets cargo-shear, cargo-sort, and cargo-fuzz from
  kixel-ai/dotfiles' `windows/configuration.winget`, pinned to nixpkgs's
  versions (cargo-shear 1.14.1, cargo-sort 2.1.3), in a separate dotfiles PR
  (rejected: a kodecs `just setup` recipe duplicating the flake's pins).

Measured against main 351de00: clippy, fmt, and the tests pass on Windows;
`kodecs-v4l`'s crate docs (intra-doc links and doctest) fail off Linux because
the crate is `#![cfg(target_os = "linux")]`, and `just fuzz` needs a decision
on libFuzzer with ASan under MSVC.

## Hosts

- windows - native Windows verification
