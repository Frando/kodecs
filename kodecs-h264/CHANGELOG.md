# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `split_annex_b` splits the next unit off an Annex B stream, for a codec that parses its own
  NAL unit header, such as kodecs-h265.

### Changed

- `Nalu::next` and `Parser::next` skip empty units and units whose header `Nalu::new` refuses,
  instead of returning `Err(Range)` for them, so an error means the stream holds no more.
  See [MIGRATE.md](MIGRATE.md).

## [0.2.0]

### Changed

- The crate root holds the progressive parsers, formerly `syntax`, and a writer and
  builders for them. Parsing covers progressive 8-bit 4:2:0 up to High profile, refuses
  input over its level's limits, and bounds raw NAL sizes; `SpsMetadata` reads catalog
  fields of any SPS. See [MIGRATE.md](MIGRATE.md).
- `Profile` and `Level` name every value, with `Unknown` for the rest, and type the SPS's
  `profile` and `level`. `Profile` adds the 4:4:4, scalable, multiview, and depth profiles.
- Licensed MIT OR Apache-2.0, as the derived code is gone.

### Removed

- The parser, builders, writer, and bit reader derived from cros-codecs, and the
  differential fuzz target that compared them with the new parsers.

## [0.1.0]

First release: H.264 NAL units, SPS (with VUI and HRD), PPS, and slice headers, parsed and
written. It starts from the cros-codecs parser and synthesizer moq-dev/moq's `moq-vaapi`
carried, and replaces `h264-reader` there.
