//! The start of a CELT frame (RFC 6716 §4.3, Table 56): the silence and post-filter flags,
//! transient and intra flags, and coarse band energies (§4.3.2.1), written from the RFC.

#![forbid(unsafe_code)]

use super::range::RangeDecoder;

/// What a CELT frame's header says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Header {
	pub silence: bool,
	/// The post-filter's pitch period, gain index, and tapset, when it is on.
	pub post_filter: Option<(u32, u32, usize)>,
	pub transient: bool,
	pub intra: bool,
}

/// The coarse energy model's Laplace parameters, per frame size and intra flag: for each band,
/// the probability of zero (Q8) and the decay (Q8) (libopus's `e_prob_model`).
const E_PROB_MODEL: [[[u8; 42]; 2]; 4] = [
	[
		[
			72, 127, 65, 129, 66, 128, 65, 128, 64, 128, 62, 128, 64, 128, 64, 128, 92, 78, 92, 79, 92, 78, 90, 79,
			116, 41, 115, 40, 114, 40, 132, 26, 132, 26, 145, 17, 161, 12, 176, 10, 177, 11,
		],
		[
			24, 179, 48, 138, 54, 135, 54, 132, 53, 134, 56, 133, 55, 132, 55, 132, 61, 114, 70, 96, 74, 88, 75, 88,
			87, 74, 89, 66, 91, 67, 100, 59, 108, 50, 120, 40, 122, 37, 97, 43, 78, 50,
		],
	],
	[
		[
			83, 78, 84, 81, 88, 75, 86, 74, 87, 71, 90, 73, 93, 74, 93, 74, 109, 40, 114, 36, 117, 34, 117, 34, 143,
			17, 145, 18, 146, 19, 162, 12, 165, 10, 178, 7, 189, 6, 190, 8, 177, 9,
		],
		[
			23, 178, 54, 115, 63, 102, 66, 98, 69, 99, 74, 89, 71, 91, 73, 91, 78, 89, 86, 80, 92, 66, 93, 64, 102, 59,
			103, 60, 104, 60, 117, 52, 123, 44, 138, 35, 133, 31, 97, 38, 77, 45,
		],
	],
	[
		[
			61, 90, 93, 60, 105, 42, 107, 41, 110, 45, 116, 38, 113, 38, 112, 38, 124, 26, 132, 27, 136, 19, 140, 20,
			155, 14, 159, 16, 158, 18, 170, 13, 177, 10, 187, 8, 192, 6, 175, 9, 159, 10,
		],
		[
			21, 178, 59, 110, 71, 86, 75, 85, 84, 83, 91, 66, 88, 73, 87, 72, 92, 75, 98, 72, 105, 58, 107, 54, 115,
			52, 114, 55, 112, 56, 129, 51, 132, 40, 150, 33, 140, 29, 98, 35, 77, 42,
		],
	],
	[
		[
			42, 121, 96, 66, 108, 43, 111, 40, 117, 44, 123, 32, 120, 36, 119, 33, 127, 33, 134, 34, 139, 21, 147, 23,
			152, 20, 158, 25, 154, 26, 166, 21, 173, 16, 184, 13, 184, 10, 150, 13, 139, 15,
		],
		[
			22, 178, 63, 114, 74, 82, 84, 83, 92, 82, 103, 62, 96, 72, 96, 67, 101, 73, 107, 72, 113, 55, 118, 52, 125,
			52, 118, 52, 117, 55, 135, 49, 137, 39, 157, 32, 145, 29, 97, 33, 77, 40,
		],
	],
];

/// Prediction from the previous frame, per frame size (§4.3.2.1, Q15).
const ALPHA: [f32; 4] = [
	29440.0 / 32768.0,
	26112.0 / 32768.0,
	21248.0 / 32768.0,
	16384.0 / 32768.0,
];
/// Prediction from the previous band, per frame size, and for an intra frame (Q15).
const BETA: [f32; 4] = [
	30147.0 / 32768.0,
	22282.0 / 32768.0,
	12124.0 / 32768.0,
	6554.0 / 32768.0,
];
const BETA_INTRA: f32 = 4915.0 / 32768.0;

/// Decode the header of a frame of `2.5 ms << lm` at the start of `dec`.
pub(crate) fn header(dec: &mut RangeDecoder, lm: usize) -> Header {
	let total = dec.len() as u32 * 8;
	let mut header = Header::default();
	let mut tell = dec.tell();
	if tell >= total {
		header.silence = true;
	} else if tell == 1 {
		header.silence = dec.bit_logp(15);
	}
	if header.silence {
		// A silent frame reads no more symbols; treat every bit as used.
		return header;
	}
	if tell + 16 <= total {
		if dec.bit_logp(1) {
			let octave = dec.uint(6);
			let period = (16 << octave) + dec.bits(4 + octave) - 1;
			let gain = dec.bits(3);
			let tapset = if dec.tell() + 2 <= total {
				dec.icdf(&[2, 1, 0], 2)
			} else {
				0
			};
			header.post_filter = Some((period, gain, tapset));
		}
		tell = dec.tell();
	}
	if lm > 0 && tell + 3 <= total {
		header.transient = dec.bit_logp(3);
		tell = dec.tell();
	}
	header.intra = tell + 3 <= total && dec.bit_logp(3);
	header
}

/// §4.3.2.1: add the coarse energy of bands `start..end` for each channel of `energy`, as
/// predicted from the last frame's (`energy` on entry) and the band below.
pub(crate) fn coarse_energy(
	dec: &mut RangeDecoder,
	energy: &mut [Vec<f32>],
	start: usize,
	end: usize,
	intra: bool,
	lm: usize,
) {
	let model = &E_PROB_MODEL[lm][usize::from(intra)];
	let (alpha, beta) = if intra {
		(0.0, BETA_INTRA)
	} else {
		(ALPHA[lm], BETA[lm])
	};
	// Signed, as in libopus: a hostile frame's symbols can run past its end.
	let budget = dec.len() as i32 * 8;
	let mut prev = vec![0.0f32; energy.len()];
	for band in start..end {
		for (channel, energy) in energy.iter_mut().enumerate() {
			let tell = dec.tell() as i32;
			let q = if budget - tell >= 15 {
				let i = 2 * band.min(20);
				laplace(dec, u32::from(model[i]) << 7, u32::from(model[i + 1]) << 6)
			} else if budget - tell >= 2 {
				// Zero, -1, or 1, zig-zag coded.
				let q = dec.icdf(&[2, 1, 0], 2) as i32;
				(q >> 1) ^ -(q & 1)
			} else if budget - tell >= 1 {
				-i32::from(dec.bit_logp(1))
			} else {
				-1
			} as f32;
			let old = energy[band].max(-9.0);
			energy[band] = alpha * old + prev[channel] + q;
			prev[channel] = prev[channel] + q - beta * q;
		}
	}
}

/// A Laplace-distributed integer with probability `fs` of zero in 1/32768 and each step
/// away from zero `decay` times as likely in 1/16384, every value at least 1/32768 likely.
fn laplace(dec: &mut RangeDecoder, mut fs: u32, decay: u32) -> i32 {
	const MINP: u32 = 1;
	const NMIN: u32 = 16;
	let fm = dec.decode_bin(15);
	let mut fl = 0;
	let mut value = 0i32;
	if fm >= fs {
		value += 1;
		fl = fs;
		fs = (((32768 - MINP * 2 * NMIN - fs) * (16384 - decay)) >> 15) + MINP;
		while fs > MINP && fm >= fl + 2 * fs {
			fs *= 2;
			fl += fs;
			fs = (((fs - 2 * MINP) * decay) >> 15) + MINP;
			value += 1;
		}
		if fs <= MINP {
			let steps = (fm - fl) >> 1;
			value += steps as i32;
			fl += 2 * steps * MINP;
		}
		if fm < fl + fs {
			value = -value;
		} else {
			fl += fs;
		}
	}
	dec.update(fl, (fl + fs).min(32768), 32768);
	value
}
