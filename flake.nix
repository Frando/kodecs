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
    # Pin the CLI to the 0.1.0 release commit. Update it with the harness in Cargo.lock
    # so they speak the same protocol. Swole keeps its own nixpkgs for Valgrind.
    swole = {
      url = "github:kixel-ai/swole/325c12c84fdf0bfb67b505184e5d72a53a89dabd";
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

        # C libopus, which kodecs-opus-harness loads to check Opus implementations against.
        # Built as unsafe-libopus's c2rust input was, without SIMD or runtime CPU detection,
        # and without FMA contraction, which Rust never does, so scalar float code in Rust can
        # match it bit for bit. opus_compare, an extra program, is the RFC's conformance check.
        libopus-reference =
          { version, hash }:
          pkgs.stdenv.mkDerivation {
            pname = "libopus-reference";
            inherit version;
            src = pkgs.fetchurl {
              url = "https://downloads.xiph.org/releases/opus/opus-${version}.tar.gz";
              inherit hash;
            };
            configureFlags = [
              "--disable-static"
              "--disable-doc"
              "--disable-asm"
              "--disable-rtcd"
              "--disable-intrinsics"
              "--enable-extra-programs"
            ];
            env.NIX_CFLAGS_COMPILE = "-ffp-contract=off";
            postInstall = ''
              install -Dm755 opus_compare $out/bin/opus_compare
            '';
          };
        # The version kodecs-opus transpiles.
        libopus-1_3_1 = libopus-reference {
          version = "1.3.1";
          hash = "sha256-ZbWOHiWyoRQVcBRzaj2d/qrY1BvhyBeYZvFEovtE/50=";
        };
        # The version the safe Rust core ports.
        libopus-1_6_1 = libopus-reference {
          version = "1.6.1";
          hash = "sha256-b/y1kyB76SWE3xWzJGbtZLvsmRCfAHyCIF8BlFckEaE=";
        };
        # RFC 8251's decoder test vectors.
        opus-testvectors = pkgs.fetchzip {
          url = "https://opus-codec.org/static/testvectors/opus_testvectors-rfc8251.tar.gz";
          hash = "sha256-nywaHvTvy1wbHJEStaTB+KmLGs/3qmEqNQ5O167FgeM=";
        };

        dev-shell =
          extraPackages:
          pkgs.mkShell {
            packages = [
              rust-toolchain
              quest-cli
              pkgs.just
              pkgs.cargo-shear
              pkgs.cargo-sort
              pkgs.cargo-semver-checks
              pkgs.release-plz
            ] ++ extraPackages;

            # kodecs-opus-harness's tests, fuzz target, and benches read these, and fail without them.
            env = pkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
              KODECS_LIBASOUND = "${pkgs.lib.getLib pkgs.alsa-lib}/lib/libasound.so.2";
            };
            KODECS_LIBOPUS_1_3_1 = "${libopus-1_3_1}/lib/libopus${pkgs.stdenv.hostPlatform.extensions.sharedLibrary}";
            KODECS_LIBOPUS_1_6_1 = "${libopus-1_6_1}/lib/libopus${pkgs.stdenv.hostPlatform.extensions.sharedLibrary}";
            KODECS_OPUS_COMPARE = "${libopus-1_3_1}/bin/opus_compare";
            KODECS_OPUS_TESTVECTORS = "${opus-testvectors}";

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
      in
      {
        # The quest CLI alone, to validate the tree without the full shell.
        packages.quest = quest-cli;

        # Keep the toolchain cargo-fuzz needs for sanitizers out of the stable shell.
        devShells.fuzz = pkgs.mkShell {
          packages = [
            pkgs.rust-bin.nightly."2026-11-22".minimal
            pkgs.cargo-fuzz
          ];
        };

        # `just verify`'s Verus, on its own pinned toolchain (nix/verus.nix), so the
        # default shell never fetches it. Verus releases only for Linux; elsewhere the
        # shell refuses to start.
        devShells.verus =
          if pkgs.stdenv.hostPlatform.isLinux then
            let
              verus = pkgs.callPackage ./nix/verus.nix { inherit (pkgs) rust-bin; };
            in
            pkgs.mkShell {
              packages = [
                verus
                verus.toolchain
              ];
            }
          else
            pkgs.mkShell {
              shellHook = ''
                echo "the .#verus shell needs Linux: Verus releases only for it" >&2
                exit 1
              '';
            };

        devShells.default = dev-shell [ ];
        devShells.bench = dev-shell [ swole.packages.${system}.default ];
      }
    );
}
