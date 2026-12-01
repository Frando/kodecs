# [S] Run kodecs-nvenc's GPU tests against the host driver

## Goal

On a Linux host with an NVIDIA GPU, `nix develop --command just nvidia` runs every ignored kodecs-nvenc test against the host driver and fails, rather than skips, when a driver library is missing, as `just v4l2` does for vivid.

## Plan

The dev shell's loader path lacks the host's driver libraries. On nixos (RTX 3070 Ti), `nix develop --command cargo test -p kodecs-nvenc --lib -- --ignored` fails all three GPU tests because cudarc cannot load `libcuda`; with `LD_LIBRARY_PATH=/run/opengl-driver/lib` all three pass (checked 2026-12-01 by the instructions audit, https://github.com/moq-dev/kodecs/pull/28). An agent in the docs audit had to work out the same path.

Agent: follow moq-dev/moq's `quest/m3/gpu-ci.md`, which plans `just rs nvidia` for moq's NVIDIA tests. Symlink only the libraries the crate loads (`libcuda`, `libnvidia-encode`, `libnvcuvid`, by soname) from the host's driver directory (`/run/opengl-driver/lib` on NixOS, `/usr/lib/x86_64-linux-gnu` on Ubuntu) into a private directory, put that alone on `LD_LIBRARY_PATH`, and run the ignored tests. The whole driver directory on the path would also shadow the dev shell's own libraries. Only NixOS has been checked: on Ubuntu the Nix loader doesn't search the system directories, so run the recipe there too and link any driver library those three load in turn (such as `libnvidia-ptxjitcompiler`). Name it `just nvidia`, as moq's NVIDIA branch is, so kodecs-vaapi's tests get their own recipe when that crate moves in.

Once it lands, `AGENTS.md`'s GPU-test rule names the recipe. Gating the merge queue on it follows moq's GPU CI plan.
