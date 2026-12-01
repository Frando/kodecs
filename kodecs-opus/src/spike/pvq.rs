//! CELT's PVQ decode, `alg_unquant` and the pulse codebook behind it (libopus 1.3.1's
//! `celt/vq.c` and `celt/cwrs.c`), as safe Rust over slices.

#![forbid(unsafe_code)]

use crate::celt::bands::SPREAD_NONE;
use crate::celt::cwrs::{pvq_v, PVQ_U_DATA2};
use crate::celt::entdec::{ec_dec, ec_dec_uint};
use crate::celt::mathops::{celt_cos_norm, celt_rsqrt_norm};

/// Decode `k` pulses into the band `x`, made of `b` interleaved blocks, scaled to `gain`,
/// returning which blocks hold any pulse.
pub(crate) fn alg_unquant(x: &mut [f32], k: i32, spread: i32, b: usize, dec: &mut ec_dec, gain: f32) -> u32 {
	assert!(k > 0);
	assert!(x.len() > 1);
	let mut iy = vec![0; x.len()];
	let ryy = decode_pulses(&mut iy, k, dec);
	normalise_residual(&iy, x, ryy, gain);
	exp_rotation(x, -1, b, k, spread);
	extract_collapse_mask(&iy, b)
}

/// Decode the codeword for `y.len()` dimensions and `k` pulses, returning its energy.
fn decode_pulses(y: &mut [i32], k: i32, dec: &mut ec_dec) -> f32 {
	let n = y.len() as u32;
	let index = ec_dec_uint(dec, pvq_v(n, k as u32));
	cwrsi(k, index, y)
}

/// The pulse vector with codebook index `i`, from libopus's `cwrsi`.
fn cwrsi(mut k: i32, mut i: u32, y: &mut [i32]) -> f32 {
	assert!(k > 0);
	assert!(y.len() > 1);
	let u = |n: i32, k: i32| PVQ_U_DATA2[n.min(k) as usize][n.max(k) as usize];
	// The sign of each pulse: -1 when the index lies in the upper half, else 0.
	let signed = |val: i32, s: i32| (val + s) ^ s;
	let mut yy = 0.0f32;
	// libopus holds each pulse count in 16 bits.
	let mut push = |slot: &mut i32, val: i32| {
		let val = val as i16;
		*slot = val.into();
		yy += f32::from(val) * f32::from(val);
	};
	let mut n = y.len() as i32;
	let mut slots = y.iter_mut();
	while n > 2 {
		let slot = slots.next().unwrap();
		if k >= n {
			let row = PVQ_U_DATA2[n as usize];
			let mut p = row[(k + 1) as usize];
			let s = -i32::from(i >= p);
			i = i.wrapping_sub(p & s as u32);
			let k0 = k;
			if row[n as usize] > i {
				k = n;
				loop {
					k -= 1;
					p = u(n, k);
					if p <= i {
						break;
					}
				}
			} else {
				p = row[k as usize];
				while p > i {
					k -= 1;
					p = row[k as usize];
				}
			}
			i = i.wrapping_sub(p);
			push(slot, signed(k0 - k, s));
		} else {
			let p = u(k, n);
			let q = u(k + 1, n);
			if p <= i && i < q {
				i = i.wrapping_sub(p);
				*slot = 0;
			} else {
				let s = -i32::from(i >= q);
				i = i.wrapping_sub(q & s as u32);
				let k0 = k;
				let mut p;
				loop {
					k -= 1;
					p = u(k, n);
					if p <= i {
						break;
					}
				}
				i = i.wrapping_sub(p);
				push(slot, signed(k0 - k, s));
			}
		}
		n -= 1;
	}
	let p = (2 * k + 1) as u32;
	let s = -i32::from(i >= p);
	i = i.wrapping_sub(p & s as u32);
	let k0 = k;
	k = (i.wrapping_add(1) >> 1) as i32;
	if k != 0 {
		i = i.wrapping_sub((2 * k - 1) as u32);
	}
	push(slots.next().unwrap(), signed(k0 - k, s));
	push(slots.next().unwrap(), signed(k, -(i as i32)));
	yy
}

fn normalise_residual(iy: &[i32], x: &mut [f32], ryy: f32, gain: f32) {
	let g = celt_rsqrt_norm(ryy) * gain;
	for (x, &iy) in x.iter_mut().zip(iy) {
		*x = g * iy as f32;
	}
}

/// Spread the pulses' energy across `x`'s `stride` blocks, or undo it when `dir` is negative.
fn exp_rotation(x: &mut [f32], dir: i32, stride: usize, k: i32, spread: i32) {
	const SPREAD_FACTOR: [i32; 3] = [15, 10, 5];
	let len = x.len();
	if 2 * k >= len as i32 || spread == SPREAD_NONE {
		return;
	}
	let factor = SPREAD_FACTOR[(spread - 1) as usize];
	let gain = 1.0 * len as f32 / (len as i32 + factor * k) as f32;
	let theta = 0.5 * (gain * gain);
	let c = celt_cos_norm(theta);
	let s = celt_cos_norm(1.0 - theta);
	let mut stride2 = 0;
	if len >= 8 * stride {
		stride2 = 1;
		while (stride2 * stride2 + stride2) * stride + (stride >> 2) < len {
			stride2 += 1;
		}
	}
	for block in x.chunks_exact_mut(len / stride).take(stride) {
		if dir < 0 {
			if stride2 != 0 {
				exp_rotation1(block, stride2, s, c);
			}
			exp_rotation1(block, 1, c, s);
		} else {
			exp_rotation1(block, 1, c, -s);
			if stride2 != 0 {
				exp_rotation1(block, stride2, s, -c);
			}
		}
	}
}

/// Rotate each pair `stride` apart by (`c`, `s`), forward then back.
fn exp_rotation1(x: &mut [f32], stride: usize, c: f32, s: f32) {
	let len = x.len();
	let ms = -s;
	let mut rotate = |i: usize| {
		let (x1, x2) = (x[i], x[i + stride]);
		x[i + stride] = c * x2 + s * x1;
		x[i] = c * x1 + ms * x2;
	};
	for i in 0..len.saturating_sub(stride) {
		rotate(i);
	}
	for i in (0..len.saturating_sub(2 * stride)).rev() {
		rotate(i);
	}
}

/// One bit per block of `iy`: whether it holds any pulse.
fn extract_collapse_mask(iy: &[i32], b: usize) -> u32 {
	if b <= 1 {
		return 1;
	}
	iy.chunks_exact(iy.len() / b)
		.enumerate()
		.fold(0, |mask, (block, pulses)| {
			mask | (u32::from(pulses.iter().any(|&p| p != 0)) << block)
		})
}
