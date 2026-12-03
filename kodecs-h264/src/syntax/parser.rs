//! A stream's parameter sets, and the NAL units that use them (7.3.1).

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

use super::bits::{Error, unescape};
use super::nal::{Nalu, NaluType, split_annex_b};
use super::pps::Pps;
use super::slice::SliceHeader;
use super::sps::Sps;

/// What a NAL unit held.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unit {
	/// A sequence parameter set, stored under its id.
	Sps(u8),
	/// A picture parameter set, stored under its id.
	Pps(u8),
	/// A slice, whose header parsed against the parameter sets it names.
	Slice(SliceHeader),
	/// Another NAL unit type, unparsed.
	Other(NaluType),
}

/// The parameter sets a stream has sent, by id.
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Parser {
	max_bytes: usize,
	initial_max_bytes: usize,
	/// 32 entries, by `seq_parameter_set_id`.
	sps: Vec<Option<Sps>>,
	/// 256 entries, by `pic_parameter_set_id`, each with its RBSP to parse again when its SPS
	/// changes.
	pps: Vec<Option<(Vec<u8>, Pps)>>,
}

#[cfg(verus_keep_ghost)]
verus! {
impl Parser {
	/// Every stored parameter set is well formed.
	pub closed spec fn wf(&self) -> bool {
		&&& self.max_bytes <= self.initial_max_bytes
		&&& self.sps.len() == 32
		&&& self.pps.len() == 256
		&&& forall|i: int| 0 <= i < 32 ==> (#[trigger] self.sps@[i] matches Some(s) ==> s.wf())
		&&& forall|i: int|
			0 <= i < 256 ==> (#[trigger] self.pps@[i] matches Some((_, p)) ==> p.wf())
	}
}
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl Parser {
	/// A parser that has seen no parameter sets.
	#[cfg_attr(verus_keep_ghost, verus_spec(p =>
		ensures
			p.wf(),
	))]
	pub fn new(max_bytes: usize) -> Parser {
		let mut sps: Vec<Option<Sps>> = Vec::new();
		let mut pps: Vec<Option<(Vec<u8>, Pps)>> = Vec::new();
		let mut i: usize = 0;
		#[cfg_attr(verus_keep_ghost, verus_spec(
			invariant
				i <= 256,
				pps.len() == i,
				sps.len() == if i < 32 { i } else { 32 },
				forall|j: int| 0 <= j < sps.len() ==> sps@[j] is None,
				forall|j: int| 0 <= j < pps.len() ==> pps@[j] is None,
			decreases 256 - i,
		))]
		while i < 256 {
			if i < 32 {
				sps.push(None);
			}
			pps.push(None);
			i += 1;
		}
		Parser {
			sps,
			pps,
			max_bytes,
			initial_max_bytes: max_bytes,
		}
	}

	/// Current raw NAL budget, including transport padding.
	pub fn max_nal_bytes(&self) -> usize {
		self.max_bytes
	}

	/// Frames and parses the next Annex B unit using the current stream budget, skipping empty
	/// units and ones whose header is malformed as [`Nalu::next`] does.
	#[cfg_attr(verus_keep_ghost, verus_spec(requires old(self).wf(), ensures final(self).wf(),))]
	pub fn next(&mut self, stream: &mut &[u8]) -> Result<Option<Unit>, Error> {
		#[cfg_attr(verus_keep_ghost, verus_spec(invariant self.wf(), decreases stream.len(),))]
		loop {
			let before = stream.len();
			let Some(raw) = split_annex_b(stream, self.max_bytes)? else {
				return Ok(None);
			};
			// The raw size counts leading zeros and trailing padding, not just the trimmed unit.
			if let Ok(nal) = Nalu::new(raw, self.max_bytes) {
				return Ok(Some(self.parse_unit(nal, before - stream.len() - 3)?));
			}
		}
	}

	/// Parses one NAL unit, without its start code, storing any parameter set it holds.
	#[cfg_attr(verus_keep_ghost, verus_spec(res =>
		requires
			old(self).wf(),
		ensures
			final(self).wf(),
	))]
	pub fn parse(&mut self, nal: &[u8]) -> Result<Unit, Error> {
		let unit = Nalu::new(nal, self.max_bytes)?;
		self.parse_unit(unit, nal.len())
	}

	#[cfg_attr(verus_keep_ghost, verus_spec(requires old(self).wf(), nal.payload.len() < old(self).max_bytes, ensures final(self).wf(),))]
	fn parse_unit(&mut self, nal: Nalu, raw_bytes: usize) -> Result<Unit, Error> {
		let header = nal.header;
		let rbsp = unescape(nal.payload, self.max_bytes)?;
		match header.type_ {
			NaluType::Sps => {
				let sps = Sps::from_rbsp(rbsp.as_slice())?;
				let id = sps.id;
				self.reparse_pps(&sps);
				self.sps[id as usize] = Some(sps);
				self.max_bytes = self.framing_budget();
				Ok(Unit::Sps(id))
			}
			NaluType::Pps => {
				let (id, sps_id) = Pps::ids(rbsp.as_slice())?;
				let pps = match &self.sps[sps_id as usize] {
					Some(sps) if raw_bytes > sps.limits.max_nal_bytes => return Err(Error::Budget),
					Some(sps) => Pps::parse(rbsp.as_slice(), sps)?,
					None => return Err(Error::Missing),
				};
				self.pps[id as usize] = Some((rbsp, pps));
				Ok(Unit::Pps(id))
			}
			// Data partitioning (Extended profile) and the MVC and SVC extensions, whose
			// headers start differently: refused before reading a PPS id they don't hold there.
			NaluType::SliceDpa
			| NaluType::SliceDpb
			| NaluType::SliceDpc
			| NaluType::SliceExt
			| NaluType::SliceDepth => Err(Error::Unsupported),
			NaluType::Slice | NaluType::SliceIdr => {
				let pps_id = SliceHeader::pps_id(rbsp.as_slice())?;
				let pps = match &self.pps[pps_id as usize] {
					Some((_, pps)) => pps,
					None => return Err(Error::Missing),
				};
				match &self.sps[pps.sps_id as usize] {
					Some(sps) if raw_bytes > sps.limits.max_nal_bytes => Err(Error::Budget),
					Some(sps) => Ok(Unit::Slice(SliceHeader::parse(rbsp.as_slice(), header, sps, pps)?)),
					None => Err(Error::Missing),
				}
			}
			other => Ok(Unit::Other(other)),
		}
	}
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl Parser {
	/// Before the unit identifies its SPS, any of the stored levels could apply.
	#[cfg_attr(verus_keep_ghost, verus_spec(r => requires self.wf(), ensures r <= self.initial_max_bytes,))]
	fn framing_budget(&self) -> usize {
		let mut largest: usize = 0;
		let mut i: usize = 0;
		#[cfg_attr(verus_keep_ghost, verus_spec(invariant self.wf(), i <= 32, decreases 32 - i,))]
		while i < 32 {
			if let Some(sps) = &self.sps[i] {
				largest = largest.max(sps.limits.max_nal_bytes);
			}
			i += 1;
		}
		self.initial_max_bytes.min(largest)
	}

	/// Parses each PPS naming `sps` again against it, dropping those that no longer parse.
	#[cfg_attr(verus_keep_ghost, verus_spec(
		requires
			old(self).wf(),
			sps.wf(),
		ensures
			final(self).wf(),
	))]
	fn reparse_pps(&mut self, sps: &Sps) {
		let mut i: usize = 0;
		#[cfg_attr(verus_keep_ghost, verus_spec(
			invariant
				self.wf(),
				sps.wf(),
				i <= 256,
			decreases 256 - i,
		))]
		while i < 256 {
			let reparsed = match &self.pps[i] {
				Some((rbsp, pps)) if pps.sps_id == sps.id => match Pps::parse(rbsp.as_slice(), sps) {
					Ok(pps) => Some(Some((rbsp.clone(), pps))),
					Err(_) => Some(None),
				},
				_ => None,
			};
			if let Some(entry) = reparsed {
				self.pps[i] = entry;
			}
			i += 1;
		}
	}
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl Parser {
	/// The SPS stored under `id`.
	pub fn sps(&self, id: u8) -> Option<&Sps> {
		self.sps.get(usize::from(id))?.as_ref()
	}

	/// The PPS stored under `id`.
	pub fn pps(&self, id: u8) -> Option<&Pps> {
		Some(&self.pps.get(usize::from(id))?.as_ref()?.1)
	}
}
