# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0]

First release: H.264 NAL units, SPS (with VUI and HRD), PPS, and slice headers, parsed and
written. It starts from the cros-codecs parser and synthesizer moq-dev/moq's `moq-vaapi`
carried, and replaces `h264-reader` there.
