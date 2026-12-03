//! The differential fuzz target's body: the same NAL units through the new parsers and
//! kodecs-h264's cros-codecs-derived ones, failing where they disagree.
//!
//! A disagreement is tolerated only where an `explain_*` function confirms, from the old parser's own
//! values, that the new parser refused for a reason the specification gives: the difference is
//! then a violation the old parser accepts, listed in the fuzz README.

use std::io::Cursor;

use kodecs_h264 as old;

use kodecs_h264::syntax::{
	self, Error, Limits, Marking, Mmco, Parser, PicOrderCnt, Pps, SliceHeader, SliceType, Sps, Unit,
};

/// Parses every NAL unit of an Annex B stream with both parsers, returning the first
/// unexplained disagreement.
pub fn compare(data: &[u8]) -> Result<(), String> {
	let mut escaped = Vec::new();
	syntax::escape(data, &mut escaped);
	let mut reference = Vec::new();
	old::escape(data, &mut reference);
	// The derived helper omits the final prevention byte after a cabac_zero_word.
	if reference.ends_with(&[0, 0]) {
		reference.push(3);
	}
	if escaped != reference || syntax::unescape(&escaped, escaped.len()).as_deref() != Ok(data) {
		return Err("emulation prevention disagrees".into());
	}

	let mut new = Parser::new(data.len());
	let mut old = old::Parser::default();
	// Ids whose parameter set only the old parser accepted, for an explained reason: what
	// depends on them parses against different state in each, so goes uncompared.
	let mut tainted_sps = [false; 32];
	let mut tainted_pps = [false; 256];
	// Ids whose latest PPS both parsers accepted, so both hold the same RBSP: once its SPS
	// agrees again, so does the PPS each parses from it.
	let mut shared_pps = [false; 256];
	let mut cursor = Cursor::new(data);
	let mut remaining = data;
	let mut index = 0;
	loop {
		// An empty NAL unit between two start codes is an error that leaves the cursor past its
		// start code, so the units after it still get compared.
		let input = remaining;
		let framed = syntax::Nalu::next(&mut remaining, data.len());
		let budget = new.max_nal_bytes();
		// The length difference includes leading and trailing padding. Only the fixed
		// three-byte start code is free. No-start-code input is all charged.
		let consumed = input.len() - remaining.len();
		let raw_len = if framed == Ok(None) { consumed } else { consumed - 3 };
		if raw_len > budget {
			let mut limited = input;
			if new.next(&mut limited) != Err(Error::Budget) || !limited.is_empty() {
				return Err("Annex B budget disagrees with the consumed transport bytes".into());
			}
			break;
		}
		let nalu = match old::Nalu::next(&mut cursor) {
			Ok(nalu) => nalu,
			Err(old::Error::NoStartCode) if framed == Ok(None) => break,
			Err(old::Error::Eof) if framed == Err(Error::Range) => continue,
			Err(err) => return Err(format!("Annex B framing disagrees at unit {index}: {err}, {framed:?}")),
		};
		index += 1;
		let at = |mismatch: String| format!("NAL {index}: {mismatch}");
		let bytes = nalu.as_ref();
		let invalid_header = bytes[0] & 128 != 0 || matches!(bytes[0], 7 | 8);
		match framed {
			Ok(Some(nal))
				if nal.header.unit_type == bytes[0] & 31
					&& nal.header.ref_idc == bytes[0] >> 5
					&& nal.payload == &bytes[1..] => {}
			// The derived framer ignores invalid header bits and discards any bytes after
			// an end-of-sequence or end-of-stream header (7.3.2.5-6).
			Err(Error::Range) if invalid_header => {}
			Err(Error::Range)
				if nalu.header.is_end()
					&& data[cursor.position() as usize + 1..data.len() - remaining.len()]
						.iter()
						.any(|&b| b != 0) => {}
			_ => return Err(format!("Annex B framing disagrees at unit {index}")),
		}
		let mut stream = input;
		let unit = new.next(&mut stream).and_then(|unit| unit.ok_or(Error::Eof));
		if unit == Err(Error::Budget) {
			// Framing fit the largest stored level. A PPS or slice can name a smaller one.
			let payload = syntax::unescape(&bytes[1..], budget).map_err(|_| "invalid over-budget payload")?;
			let sps_id = match bytes[0] & 31 {
				8 => Pps::ids(&payload).ok().map(|(_, id)| id),
				1 | 5 => SliceHeader::pps_id(&payload)
					.ok()
					.and_then(|id| new.pps(id))
					.map(|pps| pps.sps_id),
				_ => None,
			};
			if sps_id
				.and_then(|id| new.sps(id))
				.is_none_or(|sps| raw_len <= sps.limits.max_nal_bytes)
			{
				return Err("unexpected referenced SPS budget rejection".into());
			}
		}
		if nalu.header.type_ == old::NaluType::Sps {
			let metadata = syntax::SpsMetadata::parse(bytes, budget);
			if let Ok(Unit::Sps(id)) = unit {
				let sps = new.sps(id).unwrap();
				let meta = metadata.map_err(|e| format!("metadata refused a decoded SPS: {e:?}"))?;
				let (mut width, mut height) = (16 * sps.width_mbs, 16 * sps.height_mbs);
				if let Some(crop) = sps.crop {
					width -= crop.left + crop.right;
					height -= crop.top + crop.bottom;
				}
				if (meta.width, meta.height, meta.frame_mbs_only) != (width, height, true)
					|| meta.pic_order_cnt != sps.pic_order_cnt
					|| meta.vui.as_ref() != Ok(&sps.vui)
				{
					return Err("metadata disagrees with a decoded SPS".into());
				}
			}
		}
		let kind = nalu.header.type_;
		// The old parser ignores forbidden_zero_bit, and reads only as far as the syntax it
		// parses, so accepts forbidden sequences where they fall after it, as in slice data.
		let invalid_nal = invalid_header || forbidden(&bytes[1..]);
		if invalid_nal && unit != Err(Error::Range) {
			return Err(format!(
				"NAL {index} ({kind:?}): parsed despite breaking 7.4.1: {unit:?}"
			));
		}
		if invalid_nal || unit == Err(Error::Budget) {
			if kind == old::NaluType::Sps
				&& let Ok(theirs) = old.parse_sps(&nalu)
			{
				tainted_sps[usize::from(theirs.seq_parameter_set_id)] = true;
			} else if kind == old::NaluType::Pps
				&& let Ok(theirs) = old.parse_pps(&nalu)
			{
				let id = usize::from(theirs.pic_parameter_set_id);
				tainted_pps[id] = true;
				shared_pps[id] = false;
			}
			continue;
		}
		let rbsp = syntax::unescape(&bytes[1..], data.len()).map_err(|_| "unescape refused what forbidden passed")?;
		match kind {
			old::NaluType::Sps => {
				let theirs = old.parse_sps(&nalu).cloned();
				let explained = check(
					"SPS",
					&unit,
					&theirs,
					|ours| match (ours, &theirs) {
						(Unit::Sps(id), Ok(theirs)) => sps(new.sps(*id).unwrap(), theirs),
						_ => Err(format!("SPS parsed to {ours:?}")),
					},
					|err, theirs| explain_sps(err, theirs),
				)
				.map_err(at)?;
				if let Ok(theirs) = &theirs {
					let id = theirs.seq_parameter_set_id;
					tainted_sps[usize::from(id)] = explained;
					if !explained {
						for pps_id in 0..=255u8 {
							if shared_pps[usize::from(pps_id)] && new.pps(pps_id).is_some_and(|pps| pps.sps_id == id) {
								tainted_pps[usize::from(pps_id)] = false;
							}
						}
					}
				}
			}
			old::NaluType::Pps => {
				let theirs = old.parse_pps(&nalu).cloned();
				// Only a PPS a parser stores changes what it holds; one both refuse changes nothing.
				let ours = match unit {
					Ok(Unit::Pps(id)) => Some(id),
					_ => None,
				};
				let stored = theirs.as_ref().ok().map(|theirs| theirs.pic_parameter_set_id);
				for id in [ours, stored].into_iter().flatten() {
					shared_pps[usize::from(id)] = ours.is_some() && ours == stored;
				}
				let tainted = match Pps::ids(&rbsp) {
					Ok((id, sps_id)) if tainted_sps[usize::from(sps_id)] && (ours.is_some() || stored.is_some()) => {
						Some(id)
					}
					_ => None,
				};
				if let Some(id) = tainted {
					tainted_pps[usize::from(id)] = true;
					continue;
				}
				let explained = check(
					"PPS",
					&unit,
					&theirs,
					|ours| match (ours, &theirs) {
						(Unit::Pps(id), Ok(theirs)) => pps(new.pps(*id).unwrap(), theirs),
						_ => Err(format!("PPS parsed to {ours:?}")),
					},
					|err, theirs| explain_pps(err, theirs),
				)
				.map_err(at)?;
				if let Ok(theirs) = &theirs {
					tainted_pps[usize::from(theirs.pic_parameter_set_id)] = explained;
				}
			}
			kind if kind.is_slice() => {
				let tainted = SliceHeader::pps_id(&rbsp).is_ok_and(|id| {
					let sps_id = old.get_pps(id).map(|pps| pps.sps.seq_parameter_set_id);
					tainted_pps[usize::from(id)] || sps_id.is_some_and(|sps_id| tainted_sps[usize::from(sps_id)])
				});
				if tainted {
					continue;
				}
				let theirs = old.parse_slice_header(nalu.clone()).map(|slice| slice.header);
				let pps_of = |header: &old::SliceHeader| old.get_pps(header.pic_parameter_set_id).cloned();
				check(
					"slice header",
					&unit,
					&theirs,
					|ours| match (ours, &theirs) {
						(Unit::Slice(ours), Ok(theirs)) => slice(ours, theirs, &pps_of(theirs).unwrap()),
						_ => Err(format!("slice parsed to {ours:?}")),
					},
					|err, theirs| explain_slice(err, bytes, theirs, &pps_of(theirs).unwrap()),
				)
				.map_err(at)?;
			}
			_ => {}
		}
	}
	Ok(())
}

/// Compares one NAL unit's results: equal when both parse, explained when only the old parser
/// does (returning true), and a disagreement otherwise.
fn check<T: std::fmt::Debug>(
	what: &str,
	ours: &Result<Unit, Error>,
	theirs: &Result<T, old::Error>,
	equal: impl FnOnce(&Unit) -> Result<(), String>,
	explained: impl FnOnce(Error, &T) -> bool,
) -> Result<bool, String> {
	match (ours, theirs) {
		(Ok(ours), Ok(_)) => equal(ours).map(|()| false).map_err(|field| format!("{what}: {field}")),
		(Err(_), Err(_)) => Ok(false),
		(Ok(ours), Err(err)) => Err(format!(
			"{what}: the old parser refused ({err}) what parsed to {ours:?}"
		)),
		(Err(err), Ok(theirs)) if explained(*err, theirs) => Ok(true),
		(Err(err), Ok(theirs)) => {
			let mut theirs = format!("{theirs:?}");
			theirs.truncate(3000);
			Err(format!(
				"{what}: refused ({err:?}) what the old parser read as {theirs}"
			))
		}
	}
}

macro_rules! same {
	($field:expr, $ours:expr, $theirs:expr) => {
		if ($ours) != ($theirs) {
			return Err(format!("{}: {:?} != {:?}", $field, $ours, $theirs));
		}
	};
}

fn sps(ours: &Sps, theirs: &old::Sps) -> Result<(), String> {
	same!("profile_idc", ours.profile_idc, theirs.profile_idc);
	let flags = [
		theirs.constraint_set0_flag,
		theirs.constraint_set1_flag,
		theirs.constraint_set2_flag,
		theirs.constraint_set3_flag,
		theirs.constraint_set4_flag,
		theirs.constraint_set5_flag,
	];
	for (bit, flag) in flags.into_iter().enumerate() {
		same!("constraint flags", ours.constraint_flags & (0x80 >> bit) != 0, flag);
	}
	same!("level_idc", ours.level_idc, theirs.level_idc);
	same!("seq_parameter_set_id", ours.id, theirs.seq_parameter_set_id);
	same!(
		"seq_scaling_matrix_present_flag",
		ours.scaling.is_some(),
		theirs.seq_scaling_matrix_present_flag
	);
	if let Some(m) = &ours.scaling {
		same!("scaling lists 4x4", m.lists_4x4, theirs.scaling_lists_4x4.concat());
		same!("scaling lists 8x8", m.lists_8x8, theirs.scaling_lists_8x8[..2].concat());
	}
	same!(
		"log2_max_frame_num_minus4",
		ours.log2_max_frame_num - 4,
		theirs.log2_max_frame_num_minus4
	);
	match &ours.pic_order_cnt {
		PicOrderCnt::Lsb { log2_max_lsb } => {
			same!("pic_order_cnt_type", 0, theirs.pic_order_cnt_type);
			same!(
				"log2_max_pic_order_cnt_lsb_minus4",
				log2_max_lsb - 4,
				theirs.log2_max_pic_order_cnt_lsb_minus4
			);
		}
		PicOrderCnt::Cycle {
			delta_always_zero,
			offset_for_non_ref_pic,
			offset_for_top_to_bottom_field,
			offset_for_ref_frame,
		} => {
			same!("pic_order_cnt_type", 1, theirs.pic_order_cnt_type);
			same!(
				"delta_pic_order_always_zero_flag",
				*delta_always_zero,
				theirs.delta_pic_order_always_zero_flag
			);
			same!(
				"offset_for_non_ref_pic",
				*offset_for_non_ref_pic,
				theirs.offset_for_non_ref_pic
			);
			same!(
				"offset_for_top_to_bottom_field",
				*offset_for_top_to_bottom_field,
				theirs.offset_for_top_to_bottom_field
			);
			same!(
				"offset_for_ref_frame",
				&offset_for_ref_frame[..],
				&theirs.offset_for_ref_frame[..usize::from(theirs.num_ref_frames_in_pic_order_cnt_cycle)]
			);
		}
		PicOrderCnt::Decode => same!("pic_order_cnt_type", 2, theirs.pic_order_cnt_type),
	}
	same!("max_num_ref_frames", ours.max_num_ref_frames, theirs.max_num_ref_frames);
	same!(
		"gaps_in_frame_num_value_allowed_flag",
		ours.gaps_in_frame_num_allowed,
		theirs.gaps_in_frame_num_value_allowed_flag
	);
	same!(
		"pic_width_in_mbs_minus1",
		ours.width_mbs - 1,
		u32::from(theirs.pic_width_in_mbs_minus1)
	);
	same!(
		"pic_height_in_map_units_minus1",
		ours.height_mbs - 1,
		u32::from(theirs.pic_height_in_map_units_minus1)
	);
	same!(
		"direct_8x8_inference_flag",
		ours.direct_8x8_inference,
		theirs.direct_8x8_inference_flag
	);
	same!("frame_cropping_flag", ours.crop.is_some(), theirs.frame_cropping_flag);
	if let Some(crop) = ours.crop {
		same!(
			"frame_crop offsets",
			[crop.left, crop.right, crop.top, crop.bottom],
			[
				2 * theirs.frame_crop_left_offset,
				2 * theirs.frame_crop_right_offset,
				2 * theirs.frame_crop_top_offset,
				2 * theirs.frame_crop_bottom_offset
			]
		);
	}
	same!(
		"vui_parameters_present_flag",
		ours.vui.is_some(),
		theirs.vui_parameters_present_flag
	);
	if let Some(vui) = &ours.vui {
		let theirs = &theirs.vui_parameters;
		same!(
			"aspect_ratio_info_present_flag",
			vui.aspect_ratio.is_some(),
			theirs.aspect_ratio_info_present_flag
		);
		if let Some(ar) = vui.aspect_ratio {
			same!("aspect_ratio_idc", ar.idc, theirs.aspect_ratio_idc);
			if ar.idc == 255 {
				same!(
					"sar",
					(ar.sar_width, ar.sar_height),
					(theirs.sar_width, theirs.sar_height)
				);
			}
		}
		same!(
			"overscan_info_present_flag",
			vui.overscan_appropriate.is_some(),
			theirs.overscan_info_present_flag
		);
		if let Some(appropriate) = vui.overscan_appropriate {
			same!(
				"overscan_appropriate_flag",
				appropriate,
				theirs.overscan_appropriate_flag
			);
		}
		same!(
			"video_signal_type_present_flag",
			vui.video_signal.is_some(),
			theirs.video_signal_type_present_flag
		);
		if let Some(signal) = vui.video_signal {
			same!("video_format", signal.video_format, theirs.video_format);
			same!("video_full_range_flag", signal.full_range, theirs.video_full_range_flag);
			same!(
				"colour_description_present_flag",
				signal.colour.is_some(),
				theirs.colour_description_present_flag
			);
			if let Some(c) = signal.colour {
				same!(
					"colour description",
					(c.primaries, c.transfer, c.matrix),
					(
						theirs.colour_primaries,
						theirs.transfer_characteristics,
						theirs.matrix_coefficients
					)
				);
			}
		}
		same!(
			"chroma_loc_info_present_flag",
			vui.chroma_loc.is_some(),
			theirs.chroma_loc_info_present_flag
		);
		if let Some(loc) = vui.chroma_loc {
			same!(
				"chroma_sample_loc_type",
				loc,
				[
					theirs.chroma_sample_loc_type_top_field,
					theirs.chroma_sample_loc_type_bottom_field
				]
			);
		}
		same!(
			"timing_info_present_flag",
			vui.timing.is_some(),
			theirs.timing_info_present_flag
		);
		if let Some(t) = vui.timing {
			same!(
				"timing",
				(t.num_units_in_tick, t.time_scale, t.fixed_frame_rate),
				(
					theirs.num_units_in_tick,
					theirs.time_scale,
					theirs.fixed_frame_rate_flag
				)
			);
		}
		for (name, ours, present, theirs) in [
			(
				"nal_hrd",
				&vui.nal_hrd,
				theirs.nal_hrd_parameters_present_flag,
				&theirs.nal_hrd_parameters,
			),
			(
				"vcl_hrd",
				&vui.vcl_hrd,
				theirs.vcl_hrd_parameters_present_flag,
				&theirs.vcl_hrd_parameters,
			),
		] {
			same!(name, ours.is_some(), present);
			if let Some(h) = ours {
				let n = h.cpbs.len();
				same!("cpb_cnt_minus1", n - 1, usize::from(theirs.cpb_cnt_minus1));
				same!("bit_rate_scale", h.bit_rate_scale, theirs.bit_rate_scale);
				same!("cpb_size_scale", h.cpb_size_scale, theirs.cpb_size_scale);
				for (i, cpb) in h.cpbs.iter().enumerate() {
					same!(
						"cpb",
						(cpb.bit_rate_value_minus1, cpb.cpb_size_value_minus1, cpb.cbr),
						(
							theirs.bit_rate_value_minus1[i],
							theirs.cpb_size_value_minus1[i],
							theirs.cbr_flag[i]
						)
					);
				}
				same!(
					"hrd delay lengths",
					(
						h.initial_cpb_removal_delay_length_minus1,
						h.cpb_removal_delay_length_minus1,
						h.dpb_output_delay_length_minus1,
						h.time_offset_length
					),
					(
						theirs.initial_cpb_removal_delay_length_minus1,
						theirs.cpb_removal_delay_length_minus1,
						theirs.dpb_output_delay_length_minus1,
						theirs.time_offset_length
					)
				);
			}
		}
		if vui.nal_hrd.is_some() || vui.vcl_hrd.is_some() {
			same!("low_delay_hrd_flag", vui.low_delay_hrd, theirs.low_delay_hrd_flag);
		}
		same!(
			"pic_struct_present_flag",
			vui.pic_struct_present,
			theirs.pic_struct_present_flag
		);
		same!(
			"bitstream_restriction_flag",
			vui.restriction.is_some(),
			theirs.bitstream_restriction_flag
		);
		if let Some(b) = vui.restriction {
			same!(
				"bitstream_restriction",
				(
					b.motion_vectors_over_pic_boundaries,
					u32::from(b.max_bytes_per_pic_denom),
					u32::from(b.max_bits_per_mb_denom),
					u32::from(b.log2_max_mv_length_horizontal),
					u32::from(b.log2_max_mv_length_vertical),
					u32::from(b.max_num_reorder_frames),
					u32::from(b.max_dec_frame_buffering)
				),
				(
					theirs.motion_vectors_over_pic_boundaries_flag,
					theirs.max_bytes_per_pic_denom,
					theirs.max_bits_per_mb_denom,
					theirs.log2_max_mv_length_horizontal,
					theirs.log2_max_mv_length_vertical,
					theirs.max_num_reorder_frames,
					theirs.max_dec_frame_buffering
				)
			);
		}
	}
	Ok(())
}

fn pps(ours: &Pps, theirs: &old::Pps) -> Result<(), String> {
	same!("pic_parameter_set_id", ours.id, theirs.pic_parameter_set_id);
	same!("seq_parameter_set_id", ours.sps_id, theirs.sps.seq_parameter_set_id);
	same!(
		"entropy_coding_mode_flag",
		ours.entropy_coding_mode,
		theirs.entropy_coding_mode_flag
	);
	same!(
		"bottom_field_pic_order_in_frame_present_flag",
		ours.bottom_field_pic_order_in_frame_present,
		theirs.bottom_field_pic_order_in_frame_present_flag
	);
	same!(
		"num_ref_idx_default_active_minus1",
		(
			ours.num_ref_idx_l0_default_active - 1,
			ours.num_ref_idx_l1_default_active - 1
		),
		(
			theirs.num_ref_idx_l0_default_active_minus1,
			theirs.num_ref_idx_l1_default_active_minus1
		)
	);
	same!("weighted_pred_flag", ours.weighted_pred, theirs.weighted_pred_flag);
	same!(
		"weighted_bipred_idc",
		ours.weighted_bipred_idc,
		theirs.weighted_bipred_idc
	);
	same!(
		"pic_init_qp_minus26",
		ours.pic_init_qp - 26,
		i32::from(theirs.pic_init_qp_minus26)
	);
	same!(
		"pic_init_qs_minus26",
		ours.pic_init_qs - 26,
		i32::from(theirs.pic_init_qs_minus26)
	);
	same!(
		"chroma_qp_index_offset",
		ours.chroma_qp_index_offset,
		i32::from(theirs.chroma_qp_index_offset)
	);
	same!(
		"deblocking_filter_control_present_flag",
		ours.deblocking_filter_control_present,
		theirs.deblocking_filter_control_present_flag
	);
	same!(
		"constrained_intra_pred_flag",
		ours.constrained_intra_pred,
		theirs.constrained_intra_pred_flag
	);
	same!(
		"redundant_pic_cnt_present_flag",
		ours.redundant_pic_cnt_present,
		theirs.redundant_pic_cnt_present_flag
	);
	same!(
		"transform_8x8_mode_flag",
		ours.transform_8x8_mode,
		theirs.transform_8x8_mode_flag
	);
	same!(
		"pic_scaling_matrix_present_flag",
		ours.scaling.is_some(),
		theirs.pic_scaling_matrix_present_flag
	);
	if let Some(m) = &ours.scaling {
		same!("scaling lists 4x4", m.lists_4x4, theirs.scaling_lists_4x4.concat());
		if ours.transform_8x8_mode {
			same!("scaling lists 8x8", m.lists_8x8, theirs.scaling_lists_8x8[..2].concat());
		}
	}
	same!(
		"second_chroma_qp_index_offset",
		ours.second_chroma_qp_index_offset,
		i32::from(theirs.second_chroma_qp_index_offset)
	);
	Ok(())
}

fn slice(ours: &SliceHeader, theirs: &old::SliceHeader, pps: &old::Pps) -> Result<(), String> {
	same!("header_bit_size", ours.header_bit_size, theirs.header_bit_size);
	same!("first_mb_in_slice", ours.first_mb_in_slice, theirs.first_mb_in_slice);
	let kind = match theirs.slice_type {
		old::SliceType::P => SliceType::P,
		old::SliceType::B => SliceType::B,
		old::SliceType::I => SliceType::I,
		other => return Err(format!("slice_type {other:?} parsed")),
	};
	same!("slice_type", ours.slice_type, kind);
	same!("pic_parameter_set_id", ours.pps_id, theirs.pic_parameter_set_id);
	same!("frame_num", ours.frame_num, u32::from(theirs.frame_num));
	if let Some(id) = ours.idr_pic_id {
		same!("idr_pic_id", id, u32::from(theirs.idr_pic_id));
	}
	same!(
		"pic_order_cnt_lsb",
		ours.pic_order_cnt_lsb,
		u32::from(theirs.pic_order_cnt_lsb)
	);
	same!(
		"delta_pic_order_cnt_bottom",
		ours.delta_pic_order_cnt_bottom,
		theirs.delta_pic_order_cnt_bottom
	);
	same!(
		"delta_pic_order_cnt",
		ours.delta_pic_order_cnt,
		theirs.delta_pic_order_cnt
	);
	same!("redundant_pic_cnt", ours.redundant_pic_cnt, theirs.redundant_pic_cnt);
	same!(
		"direct_spatial_mv_pred_flag",
		ours.direct_spatial_mv_pred,
		theirs.direct_spatial_mv_pred_flag
	);
	if kind != SliceType::I {
		same!(
			"num_ref_idx_l0_active_minus1",
			ours.num_ref_idx_l0_active - 1,
			theirs.num_ref_idx_l0_active_minus1
		);
		let modifications = |ours: &Option<Vec<syntax::Modification>>,
		                     flag: bool,
		                     theirs: &[old::RefPicListModification]|
		 -> Result<(), String> {
			same!("ref_pic_list_modification_flag", ours.is_some(), flag);
			let ours = ours.as_deref().unwrap_or_default();
			same!("ref_pic_list_modification count", ours.len(), theirs.len());
			for (ours, theirs) in ours.iter().zip(theirs) {
				same!(
					"modification_of_pic_nums_idc",
					ours.idc,
					theirs.modification_of_pic_nums_idc
				);
				let value = match ours.idc {
					2 => theirs.long_term_pic_num,
					_ => theirs.abs_diff_pic_num_minus1,
				};
				same!("modification value", ours.value, value);
			}
			Ok(())
		};
		modifications(
			&ours.modification_l0,
			theirs.ref_pic_list_modification_flag_l0,
			&theirs.ref_pic_list_modification_l0,
		)?;
		if kind == SliceType::B {
			same!(
				"num_ref_idx_l1_active_minus1",
				ours.num_ref_idx_l1_active - 1,
				theirs.num_ref_idx_l1_active_minus1
			);
			modifications(
				&ours.modification_l1,
				theirs.ref_pic_list_modification_flag_l1,
				&theirs.ref_pic_list_modification_l1,
			)?;
		}
	}
	if let Some(w) = &ours.weights {
		let t = &theirs.pred_weight_table;
		same!("luma_log2_weight_denom", w.luma_log2_denom, t.luma_log2_weight_denom);
		same!(
			"chroma_log2_weight_denom",
			w.chroma_log2_denom,
			t.chroma_log2_weight_denom
		);
		for (i, w) in w.l0.iter().enumerate() {
			same!(
				"l0 weight",
				(w.luma_weight, w.luma_offset, w.chroma_weight, w.chroma_offset),
				(
					i32::from(t.luma_weight_l0[i]),
					i32::from(t.luma_offset_l0[i]),
					t.chroma_weight_l0[i].map(i32::from),
					t.chroma_offset_l0[i].map(i32::from)
				)
			);
		}
		for (i, w) in w.l1.iter().enumerate() {
			same!(
				"l1 weight",
				(w.luma_weight, w.luma_offset, w.chroma_weight, w.chroma_offset),
				(
					i32::from(t.luma_weight_l1[i]),
					i32::from(t.luma_offset_l1[i]),
					t.chroma_weight_l1[i].map(i32::from),
					t.chroma_offset_l1[i].map(i32::from)
				)
			);
		}
	}
	if let Some(marking) = &ours.marking {
		let m = &theirs.dec_ref_pic_marking;
		match marking {
			Marking::Idr(no_output, long_term) => same!(
				"IDR marking",
				(*no_output, *long_term),
				(m.no_output_of_prior_pics_flag, m.long_term_reference_flag)
			),
			Marking::Sliding => same!(
				"adaptive_ref_pic_marking_mode_flag",
				false,
				m.adaptive_ref_pic_marking_mode_flag
			),
			Marking::Adaptive(ops) => {
				same!(
					"adaptive_ref_pic_marking_mode_flag",
					true,
					m.adaptive_ref_pic_marking_mode_flag
				);
				same!("mmco count", ops.len(), m.inner.len());
				for (op, theirs) in ops.iter().zip(&m.inner) {
					let ours = match *op {
						Mmco::ForgetShort(d) => (1, d, 0, 0),
						Mmco::ForgetLong(n) => (2, 0, n, 0),
						Mmco::ShortToLong(d, i) => (3, d, 0, i),
						Mmco::MaxLong(plus1) => (4, 0, 0, plus1),
						Mmco::ForgetAll => (5, 0, 0, 0),
						Mmco::CurrentToLong(i) => (6, 0, 0, i),
					};
					let value = match ours.0 {
						4 => theirs.max_long_term_frame_idx.to_value_plus1(),
						_ => theirs.long_term_frame_idx,
					};
					same!(
						"mmco",
						ours,
						(
							theirs.memory_management_control_operation,
							if matches!(ours.0, 1 | 3) {
								theirs.difference_of_pic_nums_minus1
							} else {
								0
							},
							if ours.0 == 2 { theirs.long_term_pic_num } else { 0 },
							if matches!(ours.0, 3 | 4 | 6) { value } else { 0 }
						)
					);
				}
			}
		}
	}
	same!("cabac_init_idc", ours.cabac_init_idc, theirs.cabac_init_idc);
	same!(
		"slice_qp_delta",
		ours.slice_qp,
		26 + i32::from(pps.pic_init_qp_minus26) + i32::from(theirs.slice_qp_delta)
	);
	same!(
		"disable_deblocking_filter_idc",
		ours.disable_deblocking_filter_idc,
		theirs.disable_deblocking_filter_idc
	);
	same!(
		"slice offsets",
		(ours.slice_alpha_c0_offset_div2, ours.slice_beta_offset_div2),
		(
			i32::from(theirs.slice_alpha_c0_offset_div2),
			i32::from(theirs.slice_beta_offset_div2)
		)
	);
	Ok(())
}

/// Whether a NAL unit's payload holds a byte sequence 7.4.1 forbids: 0x000000, 0x000001, or
/// 0x000002, or 0x000003 followed by a byte over 3.
fn forbidden(payload: &[u8]) -> bool {
	payload.windows(3).any(|w| w[0] == 0 && w[1] == 0 && w[2] < 3)
		|| payload.windows(4).any(|w| w[..3] == [0, 0, 3] && w[3] > 3)
}

/// Whether the old parser's SPS breaks the rule `err` names.
fn explain_sps(err: Error, theirs: &old::Sps) -> bool {
	match err {
		Error::Range => {
			let vui = &theirs.vui_parameters;
			let width = 16 * (u64::from(theirs.pic_width_in_mbs_minus1) + 1);
			let height = 16 * (u64::from(theirs.pic_height_in_map_units_minus1) + 1);
			let crop = [
				theirs.frame_crop_left_offset,
				theirs.frame_crop_right_offset,
				theirs.frame_crop_top_offset,
				theirs.frame_crop_bottom_offset,
			]
			.map(u64::from);
			// Table A-1 has no such level.
			Limits::new(theirs.profile_idc, theirs.constraint_set3_flag, theirs.level_idc).is_err()
				|| (theirs.frame_cropping_flag
					&& (2 * (crop[0] + crop[1]) >= width || 2 * (crop[2] + crop[3]) >= height))
				|| (theirs.vui_parameters_present_flag
					&& vui.timing_info_present_flag
					&& (vui.num_units_in_tick == 0 || vui.time_scale == 0))
				|| (theirs.vui_parameters_present_flag
					&& vui.bitstream_restriction_flag
					&& (vui.log2_max_mv_length_horizontal > 15 || vui.log2_max_mv_length_vertical > 15))
				|| (theirs.vui_parameters_present_flag && hrd_conflict(vui))
		}
		Error::Unsupported => {
			theirs.chroma_format_idc != 1
				|| theirs.bit_depth_luma_minus8 != 0
				|| theirs.bit_depth_chroma_minus8 != 0
				|| theirs.qpprime_y_zero_transform_bypass_flag
				|| !theirs.frame_mbs_only_flag
		}
		Error::Level => {
			let Ok(limits) = Limits::new(theirs.profile_idc, theirs.constraint_set3_flag, theirs.level_idc) else {
				return false;
			};
			let width = u64::from(theirs.pic_width_in_mbs_minus1) + 1;
			let height = u64::from(theirs.pic_height_in_map_units_minus1) + 1;
			let fs = width * height;
			let max_fs = u64::from(limits.max_fs);
			if fs > max_fs || width * width > 8 * max_fs || height * height > 8 * max_fs {
				return true;
			}
			let max_dpb_frames = (u64::from(limits.max_dpb_mbs) / fs).min(16);
			let vui = &theirs.vui_parameters;
			u64::from(theirs.max_num_ref_frames) > max_dpb_frames
				|| (theirs.vui_parameters_present_flag
					&& vui.bitstream_restriction_flag
					&& (vui.max_dec_frame_buffering < u32::from(theirs.max_num_ref_frames)
						|| u64::from(vui.max_dec_frame_buffering) > max_dpb_frames
						|| vui.max_num_reorder_frames > vui.max_dec_frame_buffering))
		}
		_ => false,
	}
}

/// Whether the VUI's HRDs break E.2.2: the two give different SEI field widths, or low delay
/// comes with more than one CPB.
fn hrd_conflict(vui: &old::Vui) -> bool {
	let (nal, vcl) = (&vui.nal_hrd_parameters, &vui.vcl_hrd_parameters);
	let lengths = |hrd: &old::Hrd| {
		(
			hrd.initial_cpb_removal_delay_length_minus1,
			hrd.cpb_removal_delay_length_minus1,
			hrd.dpb_output_delay_length_minus1,
			hrd.time_offset_length,
		)
	};
	let present = [
		(vui.nal_hrd_parameters_present_flag, nal),
		(vui.vcl_hrd_parameters_present_flag, vcl),
	];
	(vui.nal_hrd_parameters_present_flag && vui.vcl_hrd_parameters_present_flag && lengths(nal) != lengths(vcl))
		|| (vui.low_delay_hrd_flag && present.iter().any(|(on, hrd)| *on && hrd.cpb_cnt_minus1 > 0))
}

/// Whether the old parser's PPS breaks the rule `err` names.
fn explain_pps(_err: Error, _theirs: &old::Pps) -> bool {
	false
}

/// Whether the old parser's slice header breaks the rule `err` names.
fn explain_slice(err: Error, nal: &[u8], theirs: &old::SliceHeader, pps: &old::Pps) -> bool {
	let sps = &pps.sps;
	let kind = old::NaluType::new(nal[0] & 0x1f);
	match err {
		// The header ran into the rbsp_stop_one_bit, or there is none: the slice has no
		// slice data, or no rbsp_slice_trailing_bits.
		Error::Eof | Error::NoStopBit => {
			let rbsp = old::unescape(&nal[1..]);
			let stop = rbsp
				.iter()
				.rposition(|&byte| byte != 0)
				.map(|at| 8 * at + 7 - rbsp[at].trailing_zeros() as usize);
			stop.is_none_or(|stop| theirs.header_bit_size - 8 >= stop)
		}
		Error::Range => {
			let max_pic_num = 1u32 << (sps.log2_max_frame_num_minus4 + 4);
			let frame_mbs =
				(u32::from(sps.pic_width_in_mbs_minus1) + 1) * (u32::from(sps.pic_height_in_map_units_minus1) + 1);
			let qp = 26 + i32::from(pps.pic_init_qp_minus26) + i32::from(theirs.slice_qp_delta);
			let lists = [
				(
					theirs.num_ref_idx_l0_active_minus1,
					&theirs.ref_pic_list_modification_l0,
				),
				(
					theirs.num_ref_idx_l1_active_minus1,
					&theirs.ref_pic_list_modification_l1,
				),
			];
			let marking = &theirs.dec_ref_pic_marking;
			let refs = u32::from(sps.max_num_ref_frames);
			theirs.first_mb_in_slice >= frame_mbs
				|| (kind == old::NaluType::SliceIdr
					&& (theirs.slice_type != old::SliceType::I || theirs.frame_num != 0 || nal[0] & 0x60 == 0))
				|| !(0..=51).contains(&qp)
				|| lists.iter().any(|(minus1, ops)| {
					*minus1 > 15
						|| ops.len() > usize::from(*minus1) + 1
						|| ops
							.iter()
							.any(|op| op.modification_of_pic_nums_idc < 2 && op.abs_diff_pic_num_minus1 >= max_pic_num)
				}) || marking.inner.len() > 2 * sps.max_num_ref_frames as usize + 3
				|| (4..=6).any(|op| {
					marking
						.inner
						.iter()
						.filter(|m| m.memory_management_control_operation == op)
						.count() > 1
				}) || {
				// 5 beside any of 1 to 3, or after a 6 (7.4.3.3).
				let ops: Vec<u8> = marking
					.inner
					.iter()
					.map(|m| m.memory_management_control_operation)
					.collect();
				ops.iter()
					.position(|&op| op == 5)
					.is_some_and(|five| ops.iter().any(|op| (1..=3).contains(op)) || ops[..five].contains(&6))
			} || marking
				.inner
				.iter()
				.any(|op| match op.memory_management_control_operation {
					3 | 6 => op.long_term_frame_idx >= refs,
					4 => op.max_long_term_frame_idx.to_value_plus1() > refs,
					_ => false,
				})
		}
		// Data partitioning, and SP and SI slices, are Extended profile only.
		Error::Unsupported => {
			kind == old::NaluType::SliceDpa || matches!(theirs.slice_type, old::SliceType::Sp | old::SliceType::Si)
		}
		_ => false,
	}
}
