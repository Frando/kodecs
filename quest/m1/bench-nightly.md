# [S] kodecs benches run nightly with regression reports

## Goal

Every kodecs bench target (first `kodecs-rtmp`'s `chunk_interleaving`) runs nightly
against the previous night's tree, and a regression fails the run with the
benchmarks and intervals that moved, as moq-dev/moq's Nightly does for its
own crates.

## Plan

`kodecs-rtmp`'s bench left moq-dev/moq's nightly `rust-shared` group and its
instruction counts when it moved here (2026-11-30), so nothing times it until
this lands. It is already a swole `#[bench]` target, so reuse moq's approach:
`swole bench <previous nightly> --report` on GitHub's runners, which a public
repository may use for jobs nothing waits on. Decide whether results also feed
Kixel Quest's trend series (moq's `sh/gh/bench-report.py`) or only fail the run.

`just bench` covers the workspace's default members, which leave out
`kodecs-h264-reference` (OpenH264 and FFmpeg, and kodecs-h264's own decode bench
once [baseline](/quest/m1/kodecs-h264/decoder/baseline.md) adds it), so the
nightly also runs `just bench <previous nightly> -- -p kodecs-h264-reference`.
