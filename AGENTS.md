kodecs is a Cargo workspace of media crates that are useful without MoQ; moq-dev/moq depends on them by crates.io version. See `README.md` for the crates.

# Commands

Run inside the Nix dev shell so local tooling matches the merge queue:

```bash
nix develop --command just check  # lint, format, and compile checks
nix develop --command just test   # tests
nix develop --command just ci     # both: what the merge queue runs; run it before pushing
nix develop --command just fix    # fix what the checks can
```

On Windows, which has no Nix, run `just` from Git Bash with the tools the Nightly `windows` job pins on PATH. The merge queue gates on Linux only, so a Windows `just ci` pass does not replace the Linux one.

# Rules

- No crate here depends on a MoQ crate or MoQ concept; code that needs one stays in moq-dev/moq.
- Every crate keeps its own semver version line; release-plz publishes each version crates.io lacks on landing.
- A change spanning both repositories lands here first. Develop it in moq-dev/moq with a `[patch.crates-io]` override that never lands, then bump the published version there.
- Hardware tests (VA-API, NVENC) are `#[ignore = "requires ..."]` until a GPU host joins the merge queue to run them with `--ignored`; run without the hardware, they fail instead of returning early. V4L2 tests need only the kernel's `vivid` module, which no merge queue runner loads, so they stay ignored and the hosted Nightly runs them (`just v4l2`).

Quests: before any work, run `quest context` and follow it, or read https://github.com/kixel-ai/quest/blob/main/docs/context.md where `quest` is not installed, unless this session already holds its rules.
