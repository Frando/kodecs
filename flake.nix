{
  description = "kodecs - reusable media crates";

  # moq-dev/moq's binary cache, which already holds this shell's toolchain.
  # --accept-flake-config opts into it for one command; `fallback` builds
  # whatever the cache has expired instead of failing the substitution.
  nixConfig = {
    extra-substituters = [ "https://nix.moq.dev" ];
    extra-trusted-public-keys = [
      "nix.moq.dev-1:BZ0DtCypDFv1ESX3hxuB42yc0vitSA1YHojSmVwB5bk="
    ];
    fallback = true;
  };

  inputs = {
    # quest's nixpkgs, so every repository's dev shell gets the same C compiler and mbx
    # shares build scripts, proc-macros, and the crates built on them across repositories.
    nixpkgs.follows = "quest/nixpkgs";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    # The quest CLI, which also serves the quest guide and skills the stubs in
    # .claude/skills call. Bump the rev to upgrade them.
    quest = {
      url = "github:kixel-ai/quest";
      inputs.flake-utils.follows = "flake-utils";
    };
    # swole, the runner `just bench` times and counts each bench under; its harness crate
    # must be the same release. No `quest` follows: swole's nixpkgs pins the Valgrind its
    # counts depend on, so a bump of kodecs's quest must not move it.
    swole = {
      url = "github:kixel-ai/swole";
      inputs.flake-utils.follows = "flake-utils";
    };
  };

  outputs =
    {
      nixpkgs,
      flake-utils,
      rust-overlay,
      quest,
      swole,
      ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ (import rust-overlay) ];
        };

        rust-toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
        quest-cli = quest.packages.${system}.default;
      in
      {
        # The quest CLI alone, to validate the tree without the full shell.
        packages.quest = quest-cli;

        devShells.default = pkgs.mkShell {
          packages = [
            rust-toolchain
            quest-cli
            pkgs.just
            pkgs.cargo-shear
            pkgs.cargo-sort
            pkgs.cargo-semver-checks
            pkgs.release-plz
            swole.packages.${system}.default
            # kodecs-h264-harness decodes through libavcodec as a reference, binding it with
            # bindgen, which needs libclang.
            pkgs.ffmpeg-headless
            pkgs.pkg-config
            pkgs.rustPlatform.bindgenHook
          ];

          # The pinned toolchain goes on PATH ahead of the Cargo shim `mbx setup`
          # installs, so put the shim back in front: a bare `cargo` here then
          # reaches the shared mbx cache, as it does in moq-dev/moq's shell.
          shellHook = ''
            status=$(mbx setup --status 2>/dev/null || true)
            shim=$(printf '%s\n' "$status" | sed -n '1s/.*: //p')
            if [ -x "$shim" ]; then
              export PATH="$(dirname "$shim"):$PATH"
            fi

            # Skills invoke quest directly, so keep it ahead of host installs.
            export PATH="${quest-cli}/bin:$PATH"
          '';
        };
      }
    );
}
