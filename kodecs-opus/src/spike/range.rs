//! The range decoder of RFC 6716 §4.1, written from the RFC's text.

#![forbid(unsafe_code)]

/// Reads range-coded symbols from the front of a frame and raw bits from its back.
pub(crate) struct RangeDecoder<'a> {
	buf: &'a [u8],
	/// The next byte the range coder reads, from the front.
	offset: usize,
	/// Bytes of raw bits read, from the back.
	end_offset: usize,
	/// Raw bits read from the back but not yet returned, low bit first.
	end_window: u32,
	end_bits: u32,
	/// Bits of the frame accounted for, for `tell` (§4.1.6).
	total_bits: u32,
	rng: u32,
	val: u32,
	/// The low bit of the last byte read, which the next symbol byte starts with (§4.1.1).
	rem: u32,
}

impl<'a> RangeDecoder<'a> {
	/// §4.1.1: start decoding `buf`.
	pub(crate) fn new(buf: &'a [u8]) -> Self {
		let mut dec = Self {
			buf,
			offset: 0,
			end_offset: 0,
			end_window: 0,
			end_bits: 0,
			// The 9 bits of the first byte past the 1 already in `rng`, as libopus counts.
			total_bits: 9,
			rng: 128,
			val: 0,
			rem: 0,
		};
		let b0 = dec.next_byte();
		dec.rem = b0;
		dec.val = 127 - (b0 >> 1);
		dec.normalize();
		dec
	}

	/// A byte from the front, or zero past the end (§4.1.1).
	fn next_byte(&mut self) -> u32 {
		let byte = self.buf.get(self.offset).copied().unwrap_or(0);
		if self.offset < self.buf.len() {
			self.offset += 1;
		}
		byte.into()
	}

	/// §4.1.2.1: keep `rng` above 2**23, shifting in a byte at a time.
	fn normalize(&mut self) {
		while self.rng <= 1 << 23 {
			self.total_bits += 8;
			self.rng <<= 8;
			let byte = self.next_byte();
			// Each symbol byte is the last byte's low bit, then this one's high seven.
			let sym = ((self.rem << 8) | byte) >> 1;
			self.rem = byte;
			self.val = ((self.val << 8) + (255 & !sym)) & 0x7FFF_FFFF;
		}
	}

	/// §4.1.2: the frequency `fs` in `[0, ft)` the next symbol's interval contains.
	pub(crate) fn decode(&mut self, ft: u32) -> u32 {
		let r = self.rng / ft;
		ft - (self.val / r + 1).min(ft)
	}

	/// §4.1.3.3: [`Self::decode`] for `ft` a power of two.
	pub(crate) fn decode_bin(&mut self, bits: u32) -> u32 {
		self.decode(1 << bits)
	}

	/// §4.1.2: consume the symbol whose interval is `[fl, fh)` of `ft`.
	pub(crate) fn update(&mut self, fl: u32, fh: u32, ft: u32) {
		let r = self.rng / ft;
		self.val -= r * (ft - fh);
		self.rng = if fl > 0 {
			r * (fh - fl)
		} else {
			self.rng - r * (ft - fh)
		};
		self.normalize();
	}

	/// §4.1.3.2: a bit that is 1 with probability `1 / 2**logp`.
	pub(crate) fn bit_logp(&mut self, logp: u32) -> bool {
		let r = self.rng >> logp;
		let one = self.val < r;
		if one {
			self.rng = r;
		} else {
			self.val -= r;
			self.rng -= r;
		}
		self.normalize();
		one
	}

	/// §4.1.3.3: a symbol from an inverse cumulative table with `ftb` bits of total.
	pub(crate) fn icdf(&mut self, icdf: &[u8], ftb: u32) -> usize {
		let r = self.rng >> ftb;
		let mut s = self.rng;
		for (k, &next) in icdf.iter().enumerate() {
			let t = s;
			s = r * u32::from(next);
			if self.val >= s {
				self.val -= s;
				self.rng = t - s;
				self.normalize();
				return k;
			}
		}
		unreachable!("an inverse cumulative table ends at zero");
	}

	/// §4.1.4: `bits` raw bits from the back of the frame, low bit first.
	pub(crate) fn bits(&mut self, bits: u32) -> u32 {
		while self.end_bits < bits {
			let byte = if self.end_offset < self.buf.len() {
				self.end_offset += 1;
				self.buf[self.buf.len() - self.end_offset]
			} else {
				0
			};
			self.end_window |= u32::from(byte) << self.end_bits;
			self.end_bits += 8;
		}
		let value = self.end_window & ((1u64 << bits) - 1) as u32;
		self.end_window = ((u64::from(self.end_window)) >> bits) as u32;
		self.end_bits -= bits;
		self.total_bits += bits;
		value
	}

	/// §4.1.5: an integer in `[0, ft)`, its high 8 bits range coded and the rest raw.
	pub(crate) fn uint(&mut self, ft: u32) -> u32 {
		assert!(ft > 1);
		let ftb = 32 - (ft - 1).leading_zeros();
		if ftb > 8 {
			let raw = ftb - 8;
			let top = ((ft - 1) >> raw) + 1;
			let s = self.decode(top);
			self.update(s, s + 1, top);
			let value = (s << raw) | self.bits(raw);
			// A value past `ft` is corrupt; libopus clamps it and flags the error.
			value.min(ft - 1)
		} else {
			let s = self.decode(ft);
			self.update(s, s + 1, ft);
			s
		}
	}

	/// §4.1.6.1: whole bits used so far, rounded up.
	pub(crate) fn tell(&self) -> u32 {
		self.total_bits - (32 - self.rng.leading_zeros())
	}

	/// §4.1.6.2: bits used so far in 1/8 bits, rounded up.
	pub(crate) fn tell_frac(&self) -> u32 {
		let nbits = self.total_bits << 3;
		let mut l = 32 - self.rng.leading_zeros();
		let mut r = self.rng >> (l - 16);
		for _ in 0..3 {
			r = (r * r) >> 15;
			let b = r >> 16;
			l = (l << 1) | b;
			r >>= b;
		}
		nbits - l
	}

	/// The frame's length in bytes.
	pub(crate) fn len(&self) -> usize {
		self.buf.len()
	}
}
