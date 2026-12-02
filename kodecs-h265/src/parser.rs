use std::collections::BTreeMap;
use std::sync::Arc;

use kodecs_h264::BitReader;

use crate::{Error, Nalu, NaluType, Pps, Result, Slice, SliceHeader, Sps, Vps};

/// Parses a base-layer stream's parameter sets and slice headers, keeping the parameter sets
/// active for the slices after them.
///
/// NAL units of a layer above the base (`nuh_layer_id > 0`) are [`Error::Unsupported`]; a
/// decoder of the base layer discards them (Annex A).
#[derive(Clone, Debug, Default)]
pub struct Parser {
	active_vpses: BTreeMap<u8, Arc<Vps>>,
	active_spses: BTreeMap<u8, Arc<Sps>>,
	/// Each PPS with its payload, to read again when its SPS changes.
	active_ppses: BTreeMap<u8, (Arc<[u8]>, Arc<Pps>)>,
}

impl Parser {
	/// Parses a VPS and makes it active.
	pub fn parse_vps(&mut self, nalu: &Nalu) -> Result<&Arc<Vps>> {
		let vps = Vps::parse(nalu.as_ref())?;
		let key = vps.video_parameter_set_id;
		self.active_vpses.insert(key, Arc::new(vps));
		Ok(&self.active_vpses[&key])
	}

	/// Parses an SPS and makes it active, which makes the PPSes parsed against an earlier SPS
	/// of its id read again when a slice next names them.
	pub fn parse_sps(&mut self, nalu: &Nalu) -> Result<&Arc<Sps>> {
		base_layer(nalu)?;
		let sps = Sps::parse(nalu.as_ref())?;
		let key = sps.seq_parameter_set_id;
		// An unchanged SPS keeps its `Arc`, which marks the PPSes parsed against it current.
		if self.active_spses.get(&key).is_none_or(|old| **old != sps) {
			self.active_spses.insert(key, Arc::new(sps));
		}
		Ok(&self.active_spses[&key])
	}

	/// Parses a PPS against the active SPS it names, and makes it active.
	pub fn parse_pps(&mut self, nalu: &Nalu) -> Result<&Arc<Pps>> {
		if nalu.header.type_ != NaluType::Pps {
			return Err(Error::NalType(nalu.header.type_));
		}
		base_layer(nalu)?;
		let pps = self.read_pps(nalu.payload())?;
		let key = pps.pic_parameter_set_id;
		self.active_ppses.insert(key, (nalu.payload().into(), Arc::new(pps)));
		Ok(&self.active_ppses[&key].1)
	}

	fn read_pps(&self, payload: &[u8]) -> Result<Pps> {
		let mut r = BitReader::ebsp(payload);
		// 7.4.3.3.1
		let pps_id = r.read_ue_max(63)?;
		let sps_id = r.read_ue_max(15)?;
		let sps = self.active_spses.get(&sps_id).ok_or(Error::MissingSps(sps_id))?;
		let pps = Pps::read(&mut r, pps_id, Arc::clone(sps))?;
		pps.finish(r)?;
		Ok(pps)
	}

	/// The PPS `pps_id` names, read again first if its SPS has changed since.
	fn current_pps(&mut self, pps_id: u8) -> Result<Arc<Pps>> {
		let (payload, pps) = self.active_ppses.get(&pps_id).ok_or(Error::MissingPps(pps_id))?;
		let sps_id = pps.seq_parameter_set_id;
		if self
			.active_spses
			.get(&sps_id)
			.is_some_and(|sps| Arc::ptr_eq(sps, &pps.sps))
		{
			return Ok(Arc::clone(pps));
		}

		let payload = Arc::clone(payload);
		let pps = self.read_pps(&payload).inspect_err(|_| {
			self.active_ppses.remove(&pps_id);
		})?;
		let pps = Arc::new(pps);
		self.active_ppses.insert(pps_id, (payload, Arc::clone(&pps)));
		Ok(pps)
	}

	/// Parses a slice segment header against the active PPS it names.
	///
	/// A dependent slice segment's header holds only the fields it does not inherit; fill in
	/// the rest with [`Slice::replace_header`].
	pub fn parse_slice_header<'a>(&mut self, nalu: Nalu<'a>) -> Result<Slice<'a>> {
		if !nalu.header.type_.is_slice() {
			return Err(Error::NalType(nalu.header.type_));
		}
		base_layer(&nalu)?;

		let mut r = BitReader::ebsp(nalu.payload());
		// The PPS id, after `first_slice_segment_in_pic_flag` and `no_output_of_prior_pics_flag`.
		let mut peek = r.clone();
		peek.skip_bits(1 + usize::from(nalu.header.type_.is_irap()))?;
		let pps = self.current_pps(peek.read_ue_max(63)?)?;

		let header = SliceHeader::read(&nalu, &pps, &mut r)?;
		// 7.3.8.1: slice data follows the header, holding at least one coding tree unit.
		if !r.has_more_rbsp_data() {
			return Err(Error::Invalid("slice segment header without slice data"));
		}
		Ok(Slice { header, nalu })
	}

	/// The active VPS of id `vps_id`, if any.
	pub fn get_vps(&self, vps_id: u8) -> Option<&Arc<Vps>> {
		self.active_vpses.get(&vps_id)
	}

	/// The active SPS of id `sps_id`, if any.
	pub fn get_sps(&self, sps_id: u8) -> Option<&Arc<Sps>> {
		self.active_spses.get(&sps_id)
	}

	/// The active PPS of id `pps_id`, if any, as parsed against the SPS active then.
	pub fn get_pps(&self, pps_id: u8) -> Option<&Arc<Pps>> {
		self.active_ppses.get(&pps_id).map(|(_, pps)| pps)
	}
}

/// Refuses a NAL unit of a layer above the base, which a parameter set id of the base layer's
/// would otherwise collide with.
fn base_layer(nalu: &Nalu) -> Result<()> {
	match nalu.header.nuh_layer_id {
		0 => Ok(()),
		_ => Err(Error::Unsupported("a layer above the base layer")),
	}
}
