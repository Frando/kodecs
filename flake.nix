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

        # The ITU-T H.264.1 conformance archives kodecs-h264-harness checks against, one
        # fixed-output fetch each, pinned by conformance.txt's sha256, so a host's store and
        # the binary caches serve them instead of the ITU's slow server. Not in the dev shell,
        # whose every user (release, fuzzing, V4L2) would fetch 1.6 GB; the justfile's test,
        # reference, and bench recipes build it.
        h264-conformance =
          let
            lines = pkgs.lib.splitString "\n" (builtins.readFile ./kodecs-h264-harness/conformance.txt);
            entries = builtins.filter (line: line != "" && !pkgs.lib.hasPrefix "#" line) lines;
            fetch =
              line:
              let
                fields = builtins.filter (field: builtins.isString field && field != "") (
                  builtins.split "[[:space:]]+" line
                );
                path = builtins.elemAt fields 0;
              in
              {
                name = baseNameOf path;
                path = pkgs.fetchurl {
                  url = "https://www.itu.int/wftp3/av-arch/jvt-site/draft_conformance/${path}";
                  sha256 = builtins.elemAt fields 1;
                };
              };
          in
          pkgs.linkFarm "h264-conformance" (map fetch entries);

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
        # The version opus-pure ports.
        libopus-1_6_1 = libopus-reference {
          version = "1.6.1";
          hash = "sha256-b/y1kyB76SWE3xWzJGbtZLvsmRCfAHyCIF8BlFckEaE=";
        };
        # OpenH264, which kodecs-h264-reference loads as a reference decoder, built so the bench
        # holds kodecs-h264 to its SIMD kernels (NASM and AVX2 on x86, NEON on aarch64), at the
        # release openh264-sys2 0.9.10 vendors and binds. nixpkgs-unstable has 2.6.0, which
        # fails four more conformance streams (2.7.0 is in NixOS/nixpkgs#589315, in staging).
        openh264 = pkgs.openh264.overrideAttrs {
          version = "2.7.0";
          src = pkgs.fetchFromGitHub {
            owner = "cisco";
            repo = "openh264";
            tag = "v2.7.0";
            hash = "sha256-Elcd//UfC928mFXBwYN3L/+XegZ5aXoa/he/2Qw7YaQ=";
          };
          # 2.7.0 includes the one patch nixpkgs carries for 2.6.0.
          patches = [ ];
          # Upstream's meson build defines X86_ASM for C alone, so its C++, the whole decoder,
          # links the x86 kernels but never calls them (its Makefile defines it for both).
          postPatch = ''
            substituteInPlace meson.build \
              --replace-fail "'-DX86_ASM', language: 'c')" "'-DX86_ASM', language: ['c', 'cpp'])" \
              --replace-fail "'-DX86_32_ASM', language: 'c')" "'-DX86_32_ASM', language: ['c', 'cpp'])"
          '';
          # nixpkgs builds meson projects as `plain`, without upstream's optimization flags.
          mesonBuildType = "release";
        };
        # RFC 8251's decoder test vectors.
        opus-testvectors = pkgs.fetchzip {
          url = "https://opus-codec.org/static/testvectors/opus_testvectors-rfc8251.tar.gz";
          hash = "sha256-nywaHvTvy1wbHJEStaTB+KmLGs/3qmEqNQ5O167FgeM=";
        };
      in
      {
        # The quest CLI alone, to validate the tree without the full shell.
        packages.quest = quest-cli;
        packages.h264-conformance = h264-conformance;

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
            # kodecs-h264-reference decodes through libavcodec, binding it with bindgen,
            # which needs libclang.
            pkgs.ffmpeg-headless
            pkgs.pkg-config
            pkgs.rustPlatform.bindgenHook
          ];

          # kodecs-h264-reference's tests, fuzz target, and benches load OpenH264 from here, and
          # fail without it. Nix tracks its build, so no cache serves one without the assembly.
          KODECS_OPENH264 = "${openh264}/lib/libopenh264${pkgs.stdenv.hostPlatform.extensions.sharedLibrary}";

          # kodecs-opus-harness's tests, fuzz target, and benches read these, and fail without them.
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
      }
    );
}
