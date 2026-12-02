//! The spikes against the transpiled code they replace, which takes `unsafe` to call.

mod pvq {
	use crate::celt::cwrs::PVQ_U_DATA2;
	use crate::celt::entcode::ec_tell_frac;
	use crate::celt::entdec::ec_dec_init;
	use crate::spike::pvq::alg_unquant;

	/// Whether libopus's codebook covers `n` dimensions and `k` pulses.
	fn valid(n: usize, k: usize) -> bool {
		let fits = |n: usize, k: usize| {
			let (lo, hi) = (n.min(k), n.max(k));
			lo < PVQ_U_DATA2.len() && hi < PVQ_U_DATA2[lo].len()
		};
		fits(n, k) && fits(n, k + 1) && fits(n, k + 2)
	}

	/// Random codewords decode the same, bit for bit, through the transpiled `alg_unquant`.
	#[test]
	fn matches_transpiled() {
		let mut seed = 0x1234_5678u32;
		let mut rand = move || {
			seed ^= seed << 13;
			seed ^= seed >> 17;
			seed ^= seed << 5;
			seed
		};
		let mut checked = 0;
		while checked < 20_000 {
			let b = 1usize << (rand() % 5);
			let n = b * (1 + rand() as usize % 22);
			let k = 1 + rand() as usize % 128;
			if n < 2 || !valid(n, k) {
				continue;
			}
			let spread = (rand() % 4) as i32;
			let gain = (rand() % 1000) as f32 / 999.0;
			let mut bytes: Vec<u8> = (0..32).map(|_| rand() as u8).collect();
			let mut theirs_bytes = bytes.clone();

			let mut ours = vec![0.0f32; n];
			let mut dec = ec_dec_init(&mut bytes);
			let mask = alg_unquant(&mut ours, k as i32, spread, b, &mut dec, gain);

			let mut theirs = vec![0.0f32; n];
			let mut theirs_dec = ec_dec_init(&mut theirs_bytes);
			// SAFETY: `theirs` holds `n` samples, and the decoder is live.
			let theirs_mask = unsafe {
				crate::celt::vq::alg_unquant(
					theirs.as_mut_ptr(),
					n as i32,
					k as i32,
					spread,
					b as i32,
					&mut theirs_dec,
					gain,
				)
			};

			assert_eq!(mask, theirs_mask, "n {n} k {k} b {b}");
			assert_eq!(ec_tell_frac(&dec), ec_tell_frac(&theirs_dec));
			let bits = |x: &[f32]| x.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
			assert_eq!(bits(&ours), bits(&theirs), "n {n} k {k} b {b} spread {spread}");
			checked += 1;
		}
	}
}

/// A deterministic xorshift generator.
fn rng(mut seed: u32) -> impl FnMut() -> u32 {
	move || {
		seed ^= seed << 13;
		seed ^= seed >> 17;
		seed ^= seed << 5;
		seed
	}
}

mod range {
	use crate::celt::entcode::{ec_tell, ec_tell_frac};
	use crate::celt::entdec::{
		ec_dec_bit_logp, ec_dec_bits, ec_dec_icdf, ec_dec_init, ec_dec_uint, ec_dec_update, ec_decode,
	};
	use crate::spike::range::RangeDecoder;

	/// Random operations on random bytes read the same values, and account for the same bits,
	/// as the transpiled range decoder.
	#[test]
	fn matches_transpiled() {
		let mut rand = super::rng(0xdead_beef);
		const ICDF: [u8; 5] = [200, 120, 60, 10, 0];
		for _ in 0..2_000 {
			let len = 1 + rand() as usize % 40;
			let mut bytes: Vec<u8> = (0..len).map(|_| rand() as u8).collect();
			let ours_bytes = bytes.clone();
			let mut ours = RangeDecoder::new(&ours_bytes);
			let mut theirs = ec_dec_init(&mut bytes);
			for step in 0..64 {
				let (a, b) = match rand() % 5 {
					0 => {
						let ft = 2 + rand() % 1000;
						let s = ours.decode(ft);
						let t = ec_decode(&mut theirs, ft);
						ours.update(s, s + 1, ft);
						ec_dec_update(&mut theirs, t, t + 1, ft);
						(s, t)
					}
					1 => {
						let logp = 1 + rand() % 15;
						(
							u32::from(ours.bit_logp(logp)),
							ec_dec_bit_logp(&mut theirs, logp) as u32,
						)
					}
					2 => (ours.icdf(&ICDF, 8) as u32, ec_dec_icdf(&mut theirs, &ICDF, 8) as u32),
					3 => {
						let bits = rand() % 25;
						(ours.bits(bits), ec_dec_bits(&mut theirs, bits))
					}
					_ => {
						let ft = 2 + rand() % 100_000;
						(ours.uint(ft), ec_dec_uint(&mut theirs, ft))
					}
				};
				assert_eq!(a, b, "step {step} of {len} bytes");
				assert_eq!(ours.tell() as i32, ec_tell(&theirs));
				assert_eq!(ours.tell_frac(), ec_tell_frac(&theirs));
			}
		}
	}
}

mod celt_frame {
	use crate::celt::entcode::ec_tell;
	use crate::celt::entcode::ec_tell_frac;
	use crate::celt::entdec::{ec_dec_bit_logp, ec_dec_bits, ec_dec_icdf, ec_dec_init, ec_dec_uint};
	use crate::celt::modes::opus_custom_mode_create;
	use crate::celt::quant_bands::unquant_coarse_energy;
	use crate::spike::celt_frame::{coarse_energy, header, Header};
	use crate::spike::range::RangeDecoder;
	use crate::{Application, Encoder, Signal};

	/// CELT packets from the encoder, at each frame size and channel count.
	fn packets() -> Vec<Vec<u8>> {
		let mut packets = Vec::new();
		for channels in [1u8, 2] {
			for frame in [120, 240, 480, 960] {
				for bitrate in [16_000, 64_000, 160_000] {
					let mut encoder = Encoder::new(48_000, channels, Application::Audio).unwrap();
					encoder.set_signal(Signal::Music).unwrap();
					encoder.set_bitrate(bitrate).unwrap();
					let mut buf = [0u8; 1275];
					let mut phase = 0.0f32;
					for index in 0..40 {
						let pcm: Vec<f32> = (0..frame * usize::from(channels))
							.map(|i| {
								phase += 0.03 + 0.0001 * (index % 7) as f32;
								0.3 * phase.sin() + 0.1 * ((i * 7919 % 251) as f32 / 251.0 - 0.5)
							})
							.collect();
						let len = encoder.encode_float(&pcm, &mut buf).unwrap();
						packets.push(buf[..len].to_vec());
					}
				}
			}
		}
		packets
	}

	/// The transpiled decoder's reading of the same header, as `celt_decode_with_ec` does it.
	fn theirs_header(dec: &mut crate::celt::entdec::ec_dec, total: i32, lm: i32) -> Header {
		let mut header = Header::default();
		let mut tell = ec_tell(dec);
		if tell >= total {
			header.silence = true;
		} else if tell == 1 {
			header.silence = ec_dec_bit_logp(dec, 15) != 0;
		}
		if header.silence {
			return header;
		}
		if tell + 16 <= total {
			if ec_dec_bit_logp(dec, 1) != 0 {
				let octave = ec_dec_uint(dec, 6);
				let period = (16 << octave) + ec_dec_bits(dec, 4 + octave) - 1;
				let gain = ec_dec_bits(dec, 3);
				let tapset = if ec_tell(dec) + 2 <= total {
					ec_dec_icdf(dec, &[2, 1, 0], 2) as usize
				} else {
					0
				};
				header.post_filter = Some((period, gain, tapset));
			}
			tell = ec_tell(dec);
		}
		if lm > 0 && tell + 3 <= total {
			header.transient = ec_dec_bit_logp(dec, 3) != 0;
			tell = ec_tell(dec);
		}
		header.intra = tell + 3 <= total && ec_dec_bit_logp(dec, 3) != 0;
		header
	}

	/// Real CELT frames decode the same header and coarse energies, bit for bit, as the
	/// transpiled decoder's.
	#[test]
	fn matches_transpiled() {
		// SAFETY: a null error pointer asks for no error code; 48 kHz with 960-sample frames
		// is libopus's static mode.
		let mode = unsafe { opus_custom_mode_create(48_000, 960, std::ptr::null_mut()) };
		let mut rand = super::rng(42);
		let mut checked = 0;
		let mut seen = Header::default();
		for packet in packets() {
			let toc = packet[0];
			let config = toc >> 3;
			// Single-frame CELT packets only.
			if config < 16 || toc & 3 != 0 {
				continue;
			}
			let lm = usize::from(config & 3);
			let end = [13, 17, 19, 21][usize::from((config - 16) >> 2)];
			let channels = if toc & 4 != 0 { 2 } else { 1 };
			let data = &packet[1..];

			let mut ours = RangeDecoder::new(data);
			let ours_header = header(&mut ours, lm);
			let mut theirs_bytes = data.to_vec();
			let mut theirs = ec_dec_init(&mut theirs_bytes);
			let theirs_header = theirs_header(&mut theirs, data.len() as i32 * 8, lm as i32);
			assert_eq!(ours_header, theirs_header);
			seen.post_filter = seen.post_filter.or(ours_header.post_filter);
			seen.transient |= ours_header.transient;
			seen.intra |= ours_header.intra;
			if ours_header.silence {
				continue;
			}

			// Any previous frame's energies, the same for both.
			let previous: Vec<f32> = (0..2 * 21).map(|_| (rand() % 4000) as f32 / 100.0 - 20.0).collect();
			let mut energy: Vec<Vec<f32>> = (0..channels).map(|c| previous[c * 21..(c + 1) * 21].to_vec()).collect();
			coarse_energy(&mut ours, &mut energy, 0, end, ours_header.intra, lm);
			let mut theirs_energy = previous.clone();
			// SAFETY: `mode` is live and static, and `theirs_energy` holds both channels' 21 bands.
			unsafe {
				unquant_coarse_energy(
					mode,
					0,
					end as i32,
					theirs_energy.as_mut_ptr(),
					ours_header.intra.into(),
					&mut theirs,
					channels as i32,
					lm as i32,
				)
			};
			for (c, energy) in energy.iter().enumerate() {
				let bits = |x: &[f32]| x.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
				assert_eq!(
					bits(&energy[..end]),
					bits(&theirs_energy[c * 21..c * 21 + end]),
					"channel {c}"
				);
			}
			assert_eq!(ours.tell_frac(), ec_tell_frac(&theirs));
			checked += 1;
		}
		assert!(checked > 500, "only {checked} CELT frames");
		assert!(
			seen.post_filter.is_some() && seen.transient && seen.intra,
			"{seen:?}: a header flag never set"
		);
	}
}
