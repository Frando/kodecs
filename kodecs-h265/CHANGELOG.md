# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

- `Sps::peek_id` is public and `Pps::peek_id` is new: the parameter set id that `Parser::parse_sps` and
  `Parser::parse_pps` drop when they refuse a base-layer unit, for a caller that caches parsed sets itself.

## [0.1.0]

First release: H.265 NAL units, VPS, SPS (with VUI and HRD), PPS, and slice segment headers,
parsed. It starts from the cros-codecs parser moq-dev/moq's `moq-vaapi` carried, and replaces
that one and `moq-mux`'s own SPS parser there.
