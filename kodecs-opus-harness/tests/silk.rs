//! kodecs-opus's safe SILK port decodes SILK-only streams, clean and lost, at every output rate
//! and channel count, and RFC 8251's SILK-only vectors, bit for bit as C libopus 1.6.1 does.

use kodecs_opus::unstable::SilkOnlyDecoder;
use kodecs_opus_harness::stream::{Mode, SPECS};
use kodecs_opus_harness::{Decode, DecoderConfig, Diff, Error, Implementation, Mapping, Pattern, Version, decode, vectors};

/// The staged SILK-only decoder, driven as moq-audio drives a decoder.
struct Silk(SilkOnlyDecoder);

impl Silk {
	fn new(sample_rate: u32, channels: u8) -> Self {
		Self(SilkOnlyDecoder::new(sample_rate, channels).unwrap())
	}
}

impl Decode for Silk {
	fn decode(&mut self, packet: &[u8], pcm: &mut [f32]) -> Result<usize, Error> {
		self.0.decode_float(packet, pcm)
	}

	fn reset(&mut self) -> Result<(), Error> {
		// A full reset lands with the full decoder.
		Err(Error::Unimplemented)
	}
}

#[test]
fn streams_match_libopus() {
	let mut failures = Vec::new();
	let mut runs = 0;
	for spec in SPECS.iter().filter(|spec| spec.mode == Mode::Silk && !spec.encoder.dtx) {
		let stream = spec.reference();
		for channels in [1, 2] {
			for sample_rate in [8_000, 12_000, 16_000, 24_000, 48_000] {
				for pattern in [Pattern::Clean, Pattern::Single, Pattern::Burst, Pattern::Long] {
					let config = DecoderConfig {
						sample_rate,
						mapping: Mapping::family0(channels).unwrap(),
						gain: 0,
					};
					let mut reference = Implementation::Libopus(Version::V1_6_1).decoder(&config).unwrap();
					let expected = decode(reference.as_mut(), channels.into(), &stream.packets, pattern).unwrap();
					let mut ours = Silk::new(sample_rate, channels);
					match decode(&mut ours, channels.into(), &stream.packets, pattern) {
						Ok(actual) => {
							let diff = Diff::new(&expected, &actual);
							if !diff.exact() {
								failures.push(format!("{spec} to {channels}ch at {sample_rate} Hz {pattern}: {diff}"));
							}
						}
						Err(err) => failures.push(format!("{spec} to {channels}ch at {sample_rate} Hz {pattern}: {err}")),
					}
					runs += 1;
				}
			}
		}
	}
	// Four SILK specs without DTX, each at two channel counts, five rates, and four patterns.
	assert_eq!(runs, 160, "the harness's SILK streams changed");
	assert!(failures.is_empty(), "decodes differ:\n{}", failures.join("\n"));
}

#[test]
fn rfc8251_silk_vectors_match_libopus() {
	let mut failures = Vec::new();
	// Vectors 2 to 4 are SILK only, switching between mono and stereo.
	for number in 2..=4 {
		let packets = vectors::packets(number);
		for channels in [1, 2] {
			let expected = vectors::decode(Implementation::Libopus(Version::V1_6_1), number, channels).unwrap();
			match vectors::decode_with(&mut Silk::new(48_000, channels), channels.into(), &packets) {
				Ok(actual) => {
					let diff = Diff::new(&expected, &actual);
					if !diff.exact() {
						failures.push(format!("testvector{number:02} {channels}ch: {diff}"));
					}
				}
				Err(err) => failures.push(format!("testvector{number:02} {channels}ch: {err}")),
			}
		}
	}
	assert!(failures.is_empty(), "decodes differ:\n{}", failures.join("\n"));
}
