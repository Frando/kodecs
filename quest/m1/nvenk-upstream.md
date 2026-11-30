# [XS] nvenk has every upstream fix it needs

## Goal

nvenk carries every fix
[ViliamVadocz/nvidia-video-codec-sdk](https://github.com/ViliamVadocz/nvidia-video-codec-sdk)
has landed since the last check, each ported with its test or recorded as not
applying, and `nvenk/README.md`'s `Upstream` section names the newest upstream
commit checked.

## Plan

Moved from moq-dev/moq's vendor sync (`quest/m3/vendor-sync/nvenc.md`) with
the crate. Each run:

- Compare upstream's default branch, plus its security advisories, against the
  last checked commit. Port an XS security or correctness fix with its
  regression test, or record why it does not apply. Plan anything larger, and
  any upstream feature worth having, as its own quest. Skip dependency bumps.
- Check for a Video Codec SDK newer than 13.1, against moq-video's
  low-latency H.264/H.265 NV12 encoder and its live decoder. Driver security
  fixes belong in the installed driver, which nvenk loads but does not vendor.
- Record the newest upstream commit checked in the README's `Upstream`
  section.

Last checked (2026-10-31): upstream `master` at
[`88c2ca67`](https://github.com/ViliamVadocz/nvidia-video-codec-sdk/commit/88c2ca67406a5087ac117758d0f375d73441c040)
(2026-03-31), the base of the vendored `dynamic-loading` branch, with no newer
commits and no published advisories. NVIDIA's Video Codec SDK 13.0 and 13.1
and its 2026 security bulletins were checked; the README records why no header
update was needed (API 13.1 would raise the minimum driver to 610).

