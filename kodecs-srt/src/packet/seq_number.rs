use super::modular_num::modular_num;

modular_num! {
	pub SeqNumber(u32, 31)
}

impl SeqNumber {
	#[must_use]
	pub fn increment(&mut self) -> Self {
		let next = *self;
		*self += 1;
		next
	}

	/// How far `self` is past `other`, or 0 if it comes before, across the wrap.
	pub fn saturating_sub(self, other: Self) -> usize {
		if self > other { (self - other) as usize } else { 0 }
	}
}
