// Copyright 2022 The ChromiumOS Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bits::BitReader;
use crate::nal::{Nalu, NaluType};
use crate::{Error, Result};

pub(crate) const DEFAULT_4X4_INTRA: [u8; 16] = [6, 13, 13, 20, 20, 20, 28, 28, 28, 28, 32, 32, 32, 37, 37, 42];

pub(crate) const DEFAULT_4X4_INTER: [u8; 16] = [10, 14, 14, 20, 20, 20, 24, 24, 24, 24, 27, 27, 27, 30, 30, 34];

pub(crate) const DEFAULT_8X8_INTRA: [u8; 64] = [
	6, 10, 10, 13, 11, 13, 16, 16, 16, 16, 18, 18, 18, 18, 18, 23, 23, 23, 23, 23, 23, 25, 25, 25, 25, 25, 25, 25, 27,
	27, 27, 27, 27, 27, 27, 27, 29, 29, 29, 29, 29, 29, 29, 31, 31, 31, 31, 31, 31, 33, 33, 33, 33, 33, 36, 36, 36, 36,
	38, 38, 38, 40, 40, 42,
];

pub(crate) const DEFAULT_8X8_INTER: [u8; 64] = [
	9, 13, 13, 15, 13, 15, 17, 17, 17, 17, 19, 19, 19, 19, 19, 21, 21, 21, 21, 21, 21, 22, 22, 22, 22, 22, 22, 22, 24,
	24, 24, 24, 24, 24, 24, 24, 25, 25, 25, 25, 25, 25, 25, 27, 27, 27, 27, 27, 27, 28, 28, 28, 28, 28, 30, 30, 30, 30,
	32, 32, 32, 33, 33, 35,
];

const MAX_PPS_COUNT: u16 = 256;
const MAX_SPS_COUNT: u8 = 32;

/// The maximum number of pictures in the DPB, as per A.3.1, clause h)
const DPB_MAX_SIZE: usize = 16;

/// The most `memory_management_control_operation` entries one slice header holds: operations 1,
/// 2, and 3 each naming a distinct reference field (twice the DPB's frames each for 1 or 2, and
/// for 3), plus one each of 4, 5, and 6.
const MAX_MMCO: usize = 2 * 2 * DPB_MAX_SIZE + 3;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
/// A point in a picture.
pub struct Point<T> {
	/// `x`.
	pub x: T,
	/// `y`.
	pub y: T,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
/// A rectangle in a picture, from `min` to `max`.
pub struct Rect<T> {
	/// The top-left corner, inside the rectangle.
	pub min: Point<T>,
	/// The bottom-right corner, just outside it: `max - min` is the size.
	pub max: Point<T>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// One `ref_pic_list_modification` operation (7.3.3.1).
pub struct RefPicListModification {
	/// `modification_of_pic_nums_idc`.
	pub modification_of_pic_nums_idc: u8,
	/* if modification_of_pic_nums_idc == 0 || 1 */
	/// `abs_diff_pic_num_minus1`.
	pub abs_diff_pic_num_minus1: u32,
	/* if modification_of_pic_nums_idc == 2 */
	/// `long_term_pic_num`.
	pub long_term_pic_num: u32,
	/* if modification_of_pic_nums_idc == 4 || 5 */
	/// `abs_diff_view_idx_minus1`.
	pub abs_diff_view_idx_minus1: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// `pred_weight_table` (7.3.3.2), with absent weights at their inferred values.
pub struct PredWeightTable {
	/// `luma_log2_weight_denom`.
	pub luma_log2_weight_denom: u8,
	/// `chroma_log2_weight_denom`.
	pub chroma_log2_weight_denom: u8,

	/// `luma_weight_l0`.
	pub luma_weight_l0: [i16; 32],
	/// `luma_offset_l0`.
	pub luma_offset_l0: [i8; 32],

	/* if seq->ChromaArrayType != 0 */
	/// `chroma_weight_l0`.
	pub chroma_weight_l0: [[i16; 2]; 32],
	/// `chroma_offset_l0`.
	pub chroma_offset_l0: [[i8; 2]; 32],

	/* if slice->slice_type % 5 == 1 */
	/// `luma_weight_l1`.
	pub luma_weight_l1: [i16; 32],
	/// `luma_offset_l1`.
	pub luma_offset_l1: [i8; 32],

	/* and if seq->ChromaArrayType != 0 */
	/// `chroma_weight_l1`.
	pub chroma_weight_l1: [[i16; 2]; 32],
	/// `chroma_offset_l1`.
	pub chroma_offset_l1: [[i8; 2]; 32],
}

/// Representation of `MaxLongTermFrameIdx`.
///
/// `MaxLongTermFrameIdx` is derived from `max_long_term_frame_idx_plus1`, an unsigned integer with
/// a special value indicating "no long-term frame indices". This type allows easy conversion
/// between the actual and "plus1" representation, while ensuring that the special value is always
/// handled by the code.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaxLongTermFrameIdx {
	#[default]
	/// "No long-term frame indices".
	NoLongTermFrameIndices,
	/// The largest long-term frame index.
	Idx(u32),
}

impl MaxLongTermFrameIdx {
	/// Create a value from `max_long_term_frame_idx_plus1`.
	pub fn from_value_plus1(max_long_term_frame_idx_plus1: u32) -> Self {
		match max_long_term_frame_idx_plus1 {
			0 => Self::NoLongTermFrameIndices,
			i @ 1.. => Self::Idx(i - 1),
		}
	}

	/// Convert this value to the representation used by `max_long_term_frame_idx_plus1`.
	pub fn to_value_plus1(self) -> u32 {
		match self {
			Self::NoLongTermFrameIndices => 0,
			Self::Idx(i) => i.saturating_add(1),
		}
	}
}

impl PartialEq<u32> for MaxLongTermFrameIdx {
	fn eq(&self, other: &u32) -> bool {
		match self {
			MaxLongTermFrameIdx::NoLongTermFrameIndices => false,
			MaxLongTermFrameIdx::Idx(idx) => idx.eq(other),
		}
	}
}

impl PartialOrd<u32> for MaxLongTermFrameIdx {
	fn partial_cmp(&self, other: &u32) -> Option<std::cmp::Ordering> {
		match self {
			MaxLongTermFrameIdx::NoLongTermFrameIndices => Some(std::cmp::Ordering::Less),
			MaxLongTermFrameIdx::Idx(idx) => Some(idx.cmp(other)),
		}
	}
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// One `memory_management_control_operation` and its arguments (7.3.3.3).
pub struct RefPicMarkingInner {
	/// Specifies a control operation to be applied to affect the reference
	/// picture marking. The `memory_management_control_operation` syntax element
	/// is followed by data necessary for the operation specified by the value
	/// of `memory_management_control_operation`. The values and control
	/// operations associated with `memory_management_control_operation` are
	/// specified in Table 7-9
	pub memory_management_control_operation: u8,

	/// Used (with memory_management_control_operation equal to 3 or 1) to
	/// assign a long-term frame index to a short-term reference picture or to
	/// mark a short-term reference picture as "unused for reference".
	pub difference_of_pic_nums_minus1: u32,

	/// Used (with memory_management_control_operation equal to 2) to mark a
	/// long-term reference picture as "unused for reference".
	pub long_term_pic_num: u32,

	/// Used (with memory_management_control_operation equal to 3 or 6) to
	/// assign a long-term frame index to a picture.
	pub long_term_frame_idx: u32,

	/// Specifies the maximum value of long-term frame index allowed for
	/// long-term reference pictures (until receipt of another value of
	/// `max_long_term_frame_idx_plus1`).
	pub max_long_term_frame_idx: MaxLongTermFrameIdx,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// `dec_ref_pic_marking` (7.3.3.3).
pub struct RefPicMarking {
	/// Specifies how the previously-decoded pictures in the decoded picture
	/// buffer are treated after decoding of an IDR picture. See Annex C.
	pub no_output_of_prior_pics_flag: bool,

	/// If unset, specifies that the MaxLongTermFrameIdx variable is set equal
	/// to "no long-term frame indices" and that the IDR picture is marked as
	/// "used for short-term reference". If set, specifies that the
	/// MaxLongTermFrameIdx variable is set equal to 0 and that the current IDR
	/// picture is marked "used for long-term reference" and is assigned
	/// LongTermFrameIdx equal to 0.
	pub long_term_reference_flag: bool,

	/// Selects the reference picture marking mode of the currently decoded
	/// picture as specified in Table 7-8.
	pub adaptive_ref_pic_marking_mode_flag: bool,

	/// A Vec with additional data used in the marking process.
	pub inner: Vec<RefPicMarkingInner>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// A slice header (7.3.3), with the values the syntax infers for absent elements.
pub struct SliceHeader {
	/// Specifies the address of the first macroblock in the slice.
	pub first_mb_in_slice: u32,

	/// Specifies the coding type of the slice according to Table 7-6.
	pub slice_type: SliceType,

	/// `pic_parameter_set_id`.
	pub pic_parameter_set_id: u8,

	/// Specifies the colour plane associated with the current slice RBSP when
	/// `separate_colour_plane_flag` is set.
	pub colour_plane_id: u8,

	/// Used as an identifier for pictures and shall be represented by
	/// `log2_max_frame_num_minus4 + 4` bits in the bitstream.
	pub frame_num: u16,

	/// If set, specifies that the slice is a slice of a coded field. If not
	/// set, specifies that the slice is a slice of a coded frame.
	pub field_pic_flag: bool,

	/// If set, specifies that the slice is part of a coded bottom field. If not
	/// set, specifies that the picture is a coded top field.
	pub bottom_field_flag: bool,

	/// Identifies an IDR picture. The values of `idr_pic_id` in all the slices
	/// of an IDR picture shall remain unchanged. When two consecutive access
	/// units in decoding order are both IDR access units, the value of
	/// `idr_pic_id` in the slices of the first such IDR access unit shall
	/// differ from the `idr_pic_id` in the second such IDR access unit
	pub idr_pic_id: u16,

	/// Specifies the picture order count modulo `MaxPicOrderCntLsb` for the top
	/// field of a coded frame or for a coded field. The length of the
	/// `pic_order_cnt_lsb` syntax element is
	/// `log2_max_pic_order_cnt_lsb_minus4` + 4 bits.
	pub pic_order_cnt_lsb: u16,

	/// Specifies the picture order count difference between the bottom field
	/// and the top field of a coded frame.
	pub delta_pic_order_cnt_bottom: i32,

	/// The first entry specifies the picture order count difference from the
	/// expected picture order count for the top field of a coded frame or for a
	/// coded field as specified in clause 8.2.1 The second entry  specifies the
	/// picture order count difference from the expected picture order count for
	/// the bottom field of a coded frame specified in clause 8.2.1.
	pub delta_pic_order_cnt: [i32; 2],

	/// This value is required by V4L2 stateless decode params so it is calculated
	/// by parser while processing slice header.
	pub pic_order_cnt_bit_size: usize,

	/// Shall be equal to 0 for slices and slice data partitions belonging to
	/// the primary coded picture. The value of `redundant_pic_cnt` shall be
	/// greater than 0 for coded slices or coded slice data partitions of a
	/// redundant coded picture
	pub redundant_pic_cnt: u8,

	/// Specifies the method used in the decoding process to derive motion
	/// vectors and reference indices for inter prediction.
	pub direct_spatial_mv_pred_flag: bool,

	/// If set, specifies that the syntax element `num_ref_idx_l0_active_minus1`
	/// is present for P, SP, and B slices and that the syntax element
	/// `num_ref_idx_l1_active_minus1` is present for B slices. If not set,
	/// specifies that the syntax elements `num_ref_idx_l0_active_minus1` and
	/// `num_ref_idx_l1_active_minus1` are not present.
	pub num_ref_idx_active_override_flag: bool,

	/// Specifies the maximum reference index for reference picture list 0 that
	/// shall be used to decode the slice.
	pub num_ref_idx_l0_active_minus1: u8,

	/// Specifies the maximum reference index for reference picture list 1 that
	/// shall be used to decode the slice.
	pub num_ref_idx_l1_active_minus1: u8,

	/// If set, specifies that the syntax element `modification_of_pic_nums_idc`
	/// is present for specifying reference picture list 0. If not set,
	/// specifies that this syntax element is not present.
	pub ref_pic_list_modification_flag_l0: bool,

	/// Reference picture list 0 modification as parsed with the
	/// `ref_pic_list_modification()` process.
	pub ref_pic_list_modification_l0: Vec<RefPicListModification>,

	/// If set, specifies that the syntax element `modification_of_pic_nums_idc`
	/// is present for specifying reference picture list 1. If not set,
	/// specifies that this syntax element is not present.
	pub ref_pic_list_modification_flag_l1: bool,

	/// Reference picture list 1 modification as parsed with the
	/// `ref_pic_list_modification()` process.
	pub ref_pic_list_modification_l1: Vec<RefPicListModification>,

	/// Prediction weight table as parsed using 7.3.3.2
	pub pred_weight_table: PredWeightTable,

	/// Decoded reference picture marking parsed using 7.3.3.3
	pub dec_ref_pic_marking: RefPicMarking,

	/// This value is required by V4L2 stateless decode params so it is calculated
	/// by parser while processing slice header.
	pub dec_ref_pic_marking_bit_size: usize,

	/// Specifies the index for determining the initialization table used in the
	/// initialization process for context variables.
	pub cabac_init_idc: u8,

	/// Specifies the initial value of QP Y to be used for all the macroblocks
	/// in the slice until modified by the value of `mb_qp_delta` in the
	/// macroblock layer. The initial QPY quantization parameter for the slice
	/// is computed using 7-30.
	pub slice_qp_delta: i8,

	/// Specifies the decoding process to be used to decode P macroblocks in an
	/// SP slice.
	pub sp_for_switch_flag: bool,

	/// Specifies the value of QSY for all the macroblocks in SP and SI slices.
	/// The QSY quantization parameter for the slice is computed using 7-31.
	pub slice_qs_delta: i8,

	/// Specifies whether the operation of the deblocking filter shall be
	/// disabled across some block edges of the slice and specifies for which
	/// edges the filtering is disabled.
	pub disable_deblocking_filter_idc: u8,

	/// Specifies the offset used in accessing the α and tC0 deblocking filter
	/// tables for filtering operations controlled by the macroblocks within the
	/// slice. From this value, the offset that shall be applied when addressing
	/// these tables shall be computed using 7-32.
	pub slice_alpha_c0_offset_div2: i8,

	/// Specifies the offset used in accessing the β deblocking filter table for
	/// filtering operations controlled by the macroblocks within the slice.
	/// From this value, the offset that is applied when addressing the β table
	/// of the deblocking filter shall be computed using 7-33.
	pub slice_beta_offset_div2: i8,

	/// Same as `MaxPicNum` in the specification.
	pub max_pic_num: u32,

	/// Size of the slice_header() in bits
	pub header_bit_size: usize,

	/// Number of emulation prevention bytes (EPB) in this slice_header()
	pub n_emulation_prevention_bytes: usize,
}

/// The picture a slice codes: a frame, or one field of one.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Field {
	/// A frame.
	#[default]
	Frame,
	/// The top field.
	Top,
	/// The bottom field.
	Bottom,
}

impl Field {
	/// The field of opposite parity, or a frame for a frame.
	pub fn opposite(&self) -> Self {
		match *self {
			Field::Frame => Field::Frame,
			Field::Top => Field::Bottom,
			Field::Bottom => Field::Top,
		}
	}
}

impl SliceHeader {
	/// Returns the field that is coded by this header.
	pub fn field(&self) -> Field {
		if self.field_pic_flag {
			if self.bottom_field_flag {
				Field::Bottom
			} else {
				Field::Top
			}
		} else {
			Field::Frame
		}
	}
}

/// Builds a [`SliceHeader`] for an encoder.
pub struct SliceHeaderBuilder(SliceHeader);

impl SliceHeaderBuilder {
	/// Starts a header that uses `pps`.
	pub fn new(pps: &Pps) -> Self {
		SliceHeaderBuilder(SliceHeader {
			pic_parameter_set_id: pps.pic_parameter_set_id,
			..Default::default()
		})
	}

	/// Sets `slice_type`.
	pub fn slice_type(mut self, type_: SliceType) -> Self {
		self.0.slice_type = type_;
		self
	}

	/// Sets `first_mb_in_slice`.
	pub fn first_mb_in_slice(mut self, value: u32) -> Self {
		self.0.first_mb_in_slice = value;
		self
	}

	/// Sets `frame_num`.
	pub fn frame_num(mut self, value: u16) -> Self {
		self.0.frame_num = value;
		self
	}

	/// Sets `pic_order_cnt_lsb`.
	pub fn pic_order_cnt_lsb(mut self, value: u16) -> Self {
		self.0.pic_order_cnt_lsb = value;
		self
	}

	/// Sets `idr_pic_id`.
	pub fn idr_pic_id(mut self, value: u16) -> Self {
		self.0.idr_pic_id = value;
		self
	}

	/// Sets `num_ref_idx_active_override_flag`.
	pub fn num_ref_idx_active_override_flag(mut self, value: bool) -> Self {
		self.0.num_ref_idx_active_override_flag = value;
		self
	}

	/// Sets `num_ref_idx_l0_active_minus1`, overriding the PPS default.
	pub fn num_ref_idx_l0_active_minus1(mut self, value: u8) -> Self {
		self = self.num_ref_idx_active_override_flag(true);
		self.0.num_ref_idx_l0_active_minus1 = value;
		self
	}

	/// Sets `num_ref_idx_l0_active_minus1` from the count, overriding the PPS default.
	pub fn num_ref_idx_l0_active(self, value: u8) -> Self {
		self.num_ref_idx_l0_active_minus1(value.saturating_sub(1))
	}

	/// Sets `num_ref_idx_l1_active_minus1`, overriding the PPS default.
	pub fn num_ref_idx_l1_active_minus1(mut self, value: u8) -> Self {
		self = self.num_ref_idx_active_override_flag(true);
		self.0.num_ref_idx_l1_active_minus1 = value;
		self
	}

	/// Sets `num_ref_idx_l1_active_minus1` from the count, overriding the PPS default.
	pub fn num_ref_idx_l1_active(self, value: u8) -> Self {
		self.num_ref_idx_l1_active_minus1(value.saturating_sub(1))
	}

	/// Finishes the builder.
	pub fn build(self) -> SliceHeader {
		self.0
	}
}

/// A H264 slice. An integer number of macroblocks or macroblock pairs ordered
/// consecutively in the raster scan within a particular slice group
pub struct Slice<'a> {
	/// The slice header.
	pub header: SliceHeader,
	/// The NAL unit backing this slice.
	pub nalu: Nalu<'a>,
}

/// See table 7-6 in the specification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliceType {
	#[default]
	/// A P slice.
	P = 0,
	/// A B slice.
	B = 1,
	/// An I slice.
	I = 2,
	/// An SP slice.
	Sp = 3,
	/// An SI slice.
	Si = 4,
}

impl TryFrom<u8> for SliceType {
	type Error = Error;

	fn try_from(value: u8) -> Result<Self> {
		match value {
			0 => Ok(SliceType::P),
			1 => Ok(SliceType::B),
			2 => Ok(SliceType::I),
			3 => Ok(SliceType::Sp),
			4 => Ok(SliceType::Si),
			_ => Err(Error::Range {
				value: value.into(),
				min: 0,
				max: 4,
			}),
		}
	}
}

impl SliceType {
	/// Whether this is a P slice. See table 7-6 in the specification.
	pub fn is_p(&self) -> bool {
		matches!(self, SliceType::P)
	}

	/// Whether this is a B slice. See table 7-6 in the specification.
	pub fn is_b(&self) -> bool {
		matches!(self, SliceType::B)
	}

	/// Whether this is an I slice. See table 7-6 in the specification.
	pub fn is_i(&self) -> bool {
		matches!(self, SliceType::I)
	}

	/// Whether this is a SP slice. See table 7-6 in the specification.
	pub fn is_sp(&self) -> bool {
		matches!(self, SliceType::Sp)
	}

	/// Whether this is a SI slice. See table 7-6 in the specification.
	pub fn is_si(&self) -> bool {
		matches!(self, SliceType::Si)
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[non_exhaustive]
/// The profiles [`SpsBuilder`] writes (Annex A).
pub enum Profile {
	/// Baseline.
	Baseline = 66,
	/// Main.
	Main = 77,
	/// Extended.
	Extended = 88,
	/// High.
	High = 100,
	/// High 10.
	High10 = 110,
	/// High 4:2:2.
	High422P = 122,
}

impl TryFrom<u8> for Profile {
	type Error = Error;

	fn try_from(value: u8) -> Result<Self> {
		match value {
			66 => Ok(Profile::Baseline),
			77 => Ok(Profile::Main),
			88 => Ok(Profile::Extended),
			100 => Ok(Profile::High),
			110 => Ok(Profile::High10),
			122 => Ok(Profile::High422P),
			_ => Err(Error::Unsupported("profile_idc")),
		}
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
/// `level_idc` values (Table A-1); 1b is 9, as the High profiles code it.
pub enum Level {
	#[default]
	/// Level 1.
	L1 = 10,
	/// Level 1b.
	L1B = 9,
	/// Level 1.1.
	L1_1 = 11,
	/// Level 1.2.
	L1_2 = 12,
	/// Level 1.3.
	L1_3 = 13,
	/// Level 2.0.
	L2_0 = 20,
	/// Level 2.1.
	L2_1 = 21,
	/// Level 2.2.
	L2_2 = 22,
	/// Level 3.
	L3 = 30,
	/// Level 3.1.
	L3_1 = 31,
	/// Level 3.2.
	L3_2 = 32,
	/// Level 4.
	L4 = 40,
	/// Level 4.1.
	L4_1 = 41,
	/// Level 4.2.
	L4_2 = 42,
	/// Level 5.
	L5 = 50,
	/// Level 5.1.
	L5_1 = 51,
	/// Level 5.2.
	L5_2 = 52,
	/// Level 6.
	L6 = 60,
	/// Level 6.1.
	L6_1 = 61,
	/// Level 6.2.
	L6_2 = 62,
}

impl TryFrom<u8> for Level {
	type Error = Error;

	fn try_from(value: u8) -> Result<Self> {
		match value {
			10 => Ok(Level::L1),
			9 => Ok(Level::L1B),
			11 => Ok(Level::L1_1),
			12 => Ok(Level::L1_2),
			13 => Ok(Level::L1_3),
			20 => Ok(Level::L2_0),
			21 => Ok(Level::L2_1),
			22 => Ok(Level::L2_2),
			30 => Ok(Level::L3),
			31 => Ok(Level::L3_1),
			32 => Ok(Level::L3_2),
			40 => Ok(Level::L4),
			41 => Ok(Level::L4_1),
			42 => Ok(Level::L4_2),
			50 => Ok(Level::L5),
			51 => Ok(Level::L5_1),
			52 => Ok(Level::L5_2),
			60 => Ok(Level::L6),
			61 => Ok(Level::L6_1),
			62 => Ok(Level::L6_2),
			_ => Err(Error::Unsupported("level_idc")),
		}
	}
}

/// A H264 Sequence Parameter Set. A syntax structure containing syntax elements
/// that apply to zero or more entire coded video sequences as determined by the
/// content of a seq_parameter_set_id syntax element found in the picture
/// parameter set referred to by the pic_parameter_set_id syntax element found
/// in each slice header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sps {
	/// Identifies the sequence parameter set that is referred to by the picture
	/// parameter set
	pub seq_parameter_set_id: u8,

	/// Profile to which the coded video sequence conforms
	pub profile_idc: u8,

	/// Retains the same meaning as in the specification. See 7.4.2.1.1
	pub constraint_set0_flag: bool,
	/// Retains the same meaning as in the specification. See 7.4.2.1.1
	pub constraint_set1_flag: bool,
	/// Retains the same meaning as in the specification. See 7.4.2.1.1
	pub constraint_set2_flag: bool,
	/// Retains the same meaning as in the specification. See 7.4.2.1.1
	pub constraint_set3_flag: bool,
	/// Retains the same meaning as in the specification. See 7.4.2.1.1
	pub constraint_set4_flag: bool,
	/// Retains the same meaning as in the specification. See 7.4.2.1.1
	pub constraint_set5_flag: bool,

	/// Level to which the coded video sequence conforms; see [`Sps::level`].
	pub level_idc: u8,

	/// Specifies the chroma sampling relative to the luma sampling as specified
	/// in clause 6.2.
	pub chroma_format_idc: u8,

	/// Specifies whether the three colour components of the 4:4:4 chroma format
	/// are coded separately.
	pub separate_colour_plane_flag: bool,

	/// Specifies the bit depth of the samples of the luma array and the value
	/// of the luma quantization parameter range offset QpBdOffsetY. See 7-3 and
	/// 7-4.
	pub bit_depth_luma_minus8: u8,

	/// Specifies the bit depth of the samples of the chroma arrays and the
	/// value of the chroma quantization parameter range offset QpBdOffsetC. See
	/// 7-5 and 7-6.
	pub bit_depth_chroma_minus8: u8,

	/// qpprime_y_zero_transform_bypass_flag equal to 1 specifies that, when
	/// QP′Y is equal to 0, a transform bypass operation for the transform
	/// coefficient decoding process and picture construction process prior to
	/// deblocking filter process as specified in clause 8.5 shall be applied.
	/// qpprime_y_zero_transform_bypass_flag equal to 0 specifies that the
	/// transform coefficient decoding process and picture construction process
	/// prior to deblocking filter process shall not use the transform bypass
	/// operation
	/// QP′Y is defined in 7-38 as QP′Y = QPY + QpBdOffsetY
	pub qpprime_y_zero_transform_bypass_flag: bool,

	/// Whether `seq_scaling_list_present_flag[i]` for i = 0..7 or i = 0..11 is
	/// present or whether the sequence level scaling list shall be specified by
	/// Flat_4x4_16 for i = 0..5 and flat_8x8_16 for i = 6..11
	pub seq_scaling_matrix_present_flag: bool,

	/// 4x4 Scaling list as read with 7.3.2.1.1.1
	pub scaling_lists_4x4: [[u8; 16]; 6],
	/// 8x8 Scaling list as read with 7.3.2.1.1.1
	pub scaling_lists_8x8: [[u8; 64]; 6],

	/// Specifies the value of the variable MaxFrameNum that is used in
	/// frame_num related derivations as follows: MaxFrameNum = 2 ^
	/// (log2_max_frame_num_minus4 + 4 )
	pub log2_max_frame_num_minus4: u8,

	/// Specifies the method to decode picture order count (as specified in
	/// clause 8.2.1)
	pub pic_order_cnt_type: u8,

	/// Specifies the value of the variable MaxPicOrderCntLsb that is used in
	/// the decoding process for picture order count as specified in clause
	/// 8.2.1 as follows: MaxPicOrderCntLsb = 2 ^ (
	/// log2_max_pic_order_cnt_lsb_minus4 + 4 ).
	pub log2_max_pic_order_cnt_lsb_minus4: u8,

	/// If true, specifies that `delta_pic_order_cnt[0]` and
	/// `delta_pic_order_cnt[1]` are not present in the slice headers of the
	/// sequence and shall be inferred to be equal to 0.
	/// If false, specifies that `delta_pic_order_cnt[0]` is present in the
	/// slice headers of the sequence and `delta_pic_order_cnt[1]` may be
	/// present in the slice headers of the sequence.
	pub delta_pic_order_always_zero_flag: bool,

	/// Used to calculate the picture order count of a non-reference picture as
	/// specified in clause 8.2.1.
	pub offset_for_non_ref_pic: i32,

	/// Used to calculate the picture order count of a bottom field as specified
	/// in clause 8.2.1.
	pub offset_for_top_to_bottom_field: i32,

	/// Used in the decoding process for picture order count as specified in
	/// clause 8.2.1
	pub num_ref_frames_in_pic_order_cnt_cycle: u8,

	/// An element of a list of num_ref_frames_in_pic_order_cnt_cycle values
	/// used in the decoding process for picture order count as specified in
	/// clause 8.2.
	pub offset_for_ref_frame: [i32; 255],

	/// Specifies the maximum number of short-term and long-term reference
	/// frames, complementary reference field pairs, and non-paired reference
	/// fields that may be used by the decoding process for inter prediction of
	/// any picture in the coded video sequence. Also
	/// determines the size of the sliding window operation as specified in
	/// clause 8.2.5.3.
	pub max_num_ref_frames: u8,

	/// Specifies the allowed values of frame_num as specified in clause 7.4.3
	/// and the decoding process in case of an inferred gap between values of
	/// frame_num as specified in clause 8.2.5.2
	pub gaps_in_frame_num_value_allowed_flag: bool,

	/// Plus 1 specifies the width of each decoded picture in units of
	/// macroblocks.
	pub pic_width_in_mbs_minus1: u16,
	/// Plus 1 specifies the height in slice group map units of a decoded frame
	/// or field.
	pub pic_height_in_map_units_minus1: u16,

	/// If true,  specifies that every coded picture of the coded video sequence
	/// is a coded frame containing only frame macroblocks, else specifies that
	/// coded pictures of the coded video sequence may either be coded fields or
	/// coded frames.
	pub frame_mbs_only_flag: bool,

	/// If true, specifies the possible use of switching between frame and field
	/// macroblocks within frames, else, specifies no switching between frame
	/// and field macroblocks within a picture.
	pub mb_adaptive_frame_field_flag: bool,

	/// Specifies the method used in the derivation process for luma motion
	/// vectors for B_Skip, B_Direct_16x16 and B_Direct_8x8 as specified in
	/// clause 8.4.1.2.
	pub direct_8x8_inference_flag: bool,

	/// If true, specifies that the frame cropping offset parameters follow next
	/// in the sequence parameter, else specifies that the frame cropping offset
	/// parameters are not present
	pub frame_cropping_flag: bool,

	/// Specify the samples of the pictures in the coded video sequence that are
	/// output from the decoding process, in terms of a rectangular region
	/// specified in frame coordinates for output.
	pub frame_crop_left_offset: u32,
	/// Specify the samples of the pictures in the coded video sequence that are
	/// output from the decoding process, in terms of a rectangular region
	/// specified in frame coordinates for output.
	pub frame_crop_right_offset: u32,
	/// Specify the samples of the pictures in the coded video sequence that are
	/// output from the decoding process, in terms of a rectangular region
	/// specified in frame coordinates for output.
	pub frame_crop_top_offset: u32,
	/// Specify the samples of the pictures in the coded video sequence that are
	/// output from the decoding process, in terms of a rectangular region
	/// specified in frame coordinates for output.
	pub frame_crop_bottom_offset: u32,

	// Calculated
	/// Same as ExpectedDeltaPerPicOrderCntCycle, see 7-12 in the specification.
	pub expected_delta_per_pic_order_cnt_cycle: i64,

	/// `vui_parameters_present_flag`.
	pub vui_parameters_present_flag: bool,
	/// `vui_parameters`.
	pub vui_parameters: Vui,
}

impl Sps {
	/// Parses an SPS NAL unit, `nal` opening with its header byte.
	pub fn parse(nal: &[u8]) -> Result<Self> {
		Self::parse_with(nal, true)
	}

	/// Parses an SPS NAL unit up to its VUI, which it leaves unread, as though
	/// `vui_parameters_present_flag` were 0.
	///
	/// For an SPS whose VUI [`Sps::parse`] refuses, when only the fields before it are needed.
	pub fn parse_without_vui(nal: &[u8]) -> Result<Self> {
		Self::parse_with(nal, false)
	}

	fn parse_with(nal: &[u8], vui: bool) -> Result<Self> {
		let nalu = Nalu::new(nal)?;
		if nalu.header.type_ != NaluType::Sps {
			return Err(Error::NalType(nalu.header.type_));
		}
		let mut r = BitReader::ebsp(nalu.payload());
		let sps = Parser::read_sps(&mut r, vui)?;
		// Without the VUI, the fields after it are left unread.
		if vui {
			r.finish()?;
		}
		Ok(sps)
	}

	/// Returns the coded width of the stream.
	///
	/// See 7-13 through 7-17 in the specification.
	pub const fn width(&self) -> u32 {
		(self.pic_width_in_mbs_minus1 as u32 + 1) * 16
	}

	/// Returns the coded height of the stream.
	///
	/// See 7-13 through 7-17 in the specification.
	pub const fn height(&self) -> u32 {
		(self.pic_height_in_map_units_minus1 as u32 + 1) * 16 * (2 - self.frame_mbs_only_flag as u32)
	}

	/// Returns `ChromaArrayType`, as computed in the specification.
	pub const fn chroma_array_type(&self) -> u8 {
		match self.separate_colour_plane_flag {
			false => self.chroma_format_idc,
			true => 0,
		}
	}

	/// Returns `SubWidthC` and `SubHeightC`.
	///
	/// See table 6-1 in the specification.
	fn sub_width_height_c(&self) -> (u32, u32) {
		match (self.chroma_format_idc, self.separate_colour_plane_flag) {
			(1, false) => (2, 2),
			(2, false) => (2, 1),
			(3, false) => (1, 1),
			// undefined.
			_ => (1, 1),
		}
	}

	/// Returns `CropUnitX` and `CropUnitY`.
	///
	/// See 7-19 through 7-22 in the specification.
	fn crop_unit_x_y(&self) -> (u32, u32) {
		// A profile that doesn't code `chroma_format_idc` infers 4:2:0 (7.4.2.1.1), whatever
		// a hand-built SPS holds.
		if !codes_chroma_format(self.profile_idc) {
			return (2, 2 * (2 - u32::from(self.frame_mbs_only_flag)));
		}
		match self.chroma_array_type() {
			0 => (1, 2 - u32::from(self.frame_mbs_only_flag)),
			_ => {
				let (sub_width_c, sub_height_c) = self.sub_width_height_c();
				(sub_width_c, sub_height_c * (2 - u32::from(self.frame_mbs_only_flag)))
			}
		}
	}

	/// Same as MaxFrameNum. See 7-10 in the specification.
	pub fn max_frame_num(&self) -> u32 {
		// The parser bounds the exponent to 16; a larger one set by hand saturates.
		1u32.checked_shl(u32::from(self.log2_max_frame_num_minus4) + 4)
			.unwrap_or(u32::MAX)
	}

	/// The cropping rectangle pictures are output with (7.4.2.1.1).
	pub fn visible_rectangle(&self) -> Rect<u32> {
		if !self.frame_cropping_flag {
			return Rect {
				min: Point { x: 0, y: 0 },
				max: Point {
					x: self.width(),
					y: self.height(),
				},
			};
		}

		let (crop_unit_x, crop_unit_y) = self.crop_unit_x_y();

		let crop_left = crop_unit_x.saturating_mul(self.frame_crop_left_offset);
		let crop_right = crop_unit_x.saturating_mul(self.frame_crop_right_offset);
		let crop_top = crop_unit_y.saturating_mul(self.frame_crop_top_offset);
		let crop_bottom = crop_unit_y.saturating_mul(self.frame_crop_bottom_offset);

		Rect {
			min: Point {
				x: crop_left,
				y: crop_top,
			},
			max: Point {
				x: self.width().saturating_sub(crop_right),
				y: self.height().saturating_sub(crop_bottom),
			},
		}
	}

	/// The level `level_idc` names, `None` for a value Table A-1 lacks.
	pub fn level(&self) -> Option<Level> {
		Level::try_from(self.level_idc).ok()
	}

	/// The DPB size in frames: the larger of the level's `MaxDpbFrames` (A.3.1) and
	/// `max_num_ref_frames`, or `max(1, max_dec_frame_buffering)` when the VUI carries
	/// bitstream restrictions. `None` when the level is unknown.
	pub fn max_dpb_frames(&self) -> Option<usize> {
		let mut max_dpb_frames = std::cmp::max(self.level_dpb_frames()?, self.max_num_ref_frames.into());

		if self.vui_parameters_present_flag && self.vui_parameters.bitstream_restriction_flag {
			max_dpb_frames = std::cmp::max(1, self.vui_parameters.max_dec_frame_buffering as usize);
		}

		Some(max_dpb_frames)
	}

	/// The level whose Table A-1 limits apply, `None` for an unknown `level_idc`.
	fn level_limits(&self) -> Option<Level> {
		let level = self.level()?;
		let profile = self.profile_idc;
		// A.3.1 and A.3.2: Level 1b for Baseline, Constrained Baseline, Main and
		// Extended profile if level_idc == 11 and constraint_set3_flag == 1
		if level == Level::L1_1 && matches!(profile, 66 | 77 | 88) && self.constraint_set3_flag {
			return Some(Level::L1B);
		}
		Some(level)
	}

	/// `MaxFS` (Table A-1): the most macroblocks a frame holds, the largest of any level when
	/// `level_idc` is unknown.
	fn max_frame_size(&self) -> u64 {
		match self.level_limits() {
			Some(Level::L1 | Level::L1B) => 99,
			Some(Level::L1_1 | Level::L1_2 | Level::L1_3 | Level::L2_0) => 396,
			Some(Level::L2_1) => 792,
			Some(Level::L2_2 | Level::L3) => 1620,
			Some(Level::L3_1) => 3600,
			Some(Level::L3_2) => 5120,
			Some(Level::L4 | Level::L4_1) => 8192,
			Some(Level::L4_2) => 8704,
			Some(Level::L5) => 22080,
			Some(Level::L5_1 | Level::L5_2) => 36864,
			Some(Level::L6 | Level::L6_1 | Level::L6_2) | None => 139264,
		}
	}

	/// `MaxDpbFrames` (A.3.1 item h, A.3.2 item f): the frames the level's DPB holds, at most 16.
	/// `None` for an unknown `level_idc`.
	fn level_dpb_frames(&self) -> Option<usize> {
		let level = self.level_limits()?;

		// Table A.1
		let max_dpb_mbs: u64 = match level {
			Level::L1 => 396,
			Level::L1B => 396,
			Level::L1_1 => 900,
			Level::L1_2 => 2376,
			Level::L1_3 => 2376,
			Level::L2_0 => 2376,
			Level::L2_1 => 4752,
			Level::L2_2 => 8100,
			Level::L3 => 8100,
			Level::L3_1 => 18000,
			Level::L3_2 => 20480,
			Level::L4 => 32768,
			Level::L4_1 => 32768,
			Level::L4_2 => 34816,
			Level::L5 => 110400,
			Level::L5_1 => 184320,
			Level::L5_2 => 184320,
			Level::L6 => 696320,
			Level::L6_1 => 696320,
			Level::L6_2 => 696320,
		};

		// Never zero, since both count from one.
		let frame_mbs = u64::from(self.width() / 16) * u64::from(self.height() / 16);
		Some((max_dpb_mbs / frame_mbs).min(DPB_MAX_SIZE as u64) as usize)
	}

	/// `max_num_reorder_frames`, or the value E.2.1 infers when the VUI omits it; `None` when
	/// that inference needs a level Table A-1 lacks.
	pub fn max_num_reorder_frames(&self) -> Option<u32> {
		let vui = &self.vui_parameters;
		let present = self.vui_parameters_present_flag && vui.bitstream_restriction_flag;

		if present {
			Some(vui.max_num_reorder_frames)
		} else {
			let profile = self.profile_idc;
			if (profile == 44 || profile == 86 || profile == 100 || profile == 110 || profile == 122 || profile == 244)
				&& self.constraint_set3_flag
			{
				Some(0)
			} else {
				self.max_dpb_frames().map(|frames| frames as u32)
			}
		}
	}
}

// Hand-written: `[i32; 255]` has no `Default`.
impl Default for Sps {
	fn default() -> Self {
		Self {
			scaling_lists_4x4: [[0; 16]; 6],
			scaling_lists_8x8: [[0; 64]; 6],
			offset_for_ref_frame: [0; 255],
			seq_parameter_set_id: Default::default(),
			profile_idc: Default::default(),
			constraint_set0_flag: Default::default(),
			constraint_set1_flag: Default::default(),
			constraint_set2_flag: Default::default(),
			constraint_set3_flag: Default::default(),
			constraint_set4_flag: Default::default(),
			constraint_set5_flag: Default::default(),
			level_idc: Default::default(),
			chroma_format_idc: Default::default(),
			separate_colour_plane_flag: Default::default(),
			bit_depth_luma_minus8: Default::default(),
			bit_depth_chroma_minus8: Default::default(),
			qpprime_y_zero_transform_bypass_flag: Default::default(),
			seq_scaling_matrix_present_flag: Default::default(),
			log2_max_frame_num_minus4: Default::default(),
			pic_order_cnt_type: Default::default(),
			log2_max_pic_order_cnt_lsb_minus4: Default::default(),
			delta_pic_order_always_zero_flag: Default::default(),
			offset_for_non_ref_pic: Default::default(),
			offset_for_top_to_bottom_field: Default::default(),
			num_ref_frames_in_pic_order_cnt_cycle: Default::default(),
			max_num_ref_frames: Default::default(),
			gaps_in_frame_num_value_allowed_flag: Default::default(),
			pic_width_in_mbs_minus1: Default::default(),
			pic_height_in_map_units_minus1: Default::default(),
			frame_mbs_only_flag: Default::default(),
			mb_adaptive_frame_field_flag: Default::default(),
			direct_8x8_inference_flag: Default::default(),
			frame_cropping_flag: Default::default(),
			frame_crop_left_offset: Default::default(),
			frame_crop_right_offset: Default::default(),
			frame_crop_top_offset: Default::default(),
			frame_crop_bottom_offset: Default::default(),
			expected_delta_per_pic_order_cnt_cycle: Default::default(),
			vui_parameters_present_flag: Default::default(),
			vui_parameters: Default::default(),
		}
	}
}

/// Whether an SPS of `profile_idc` codes `chroma_format_idc` (7.3.2.1.1); the rest infer 4:2:0.
pub(crate) fn codes_chroma_format(profile_idc: u8) -> bool {
	matches!(
		profile_idc,
		100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 138 | 139 | 134 | 135
	)
}

#[derive(Default)]
/// Builds an [`Sps`] for an encoder.
///
/// The second field holds a [`frame_crop`](Self::frame_crop) in luma samples, converted to
/// crop units at [`build`](Self::build) once the profile and chroma format are final.
pub struct SpsBuilder(Sps, Option<[u32; 4]>);

impl SpsBuilder {
	/// Starts an SPS with every field zero and no VUI.
	pub fn new() -> Self {
		Default::default()
	}

	/// Sets `seq_parameter_set_id`.
	pub fn seq_parameter_set_id(mut self, value: u8) -> Self {
		self.0.seq_parameter_set_id = value;
		self
	}

	/// Sets `profile_idc`.
	pub fn profile_idc(mut self, value: Profile) -> Self {
		self.0.profile_idc = value as u8;
		self
	}

	/// Sets `level_idc`.
	pub fn level_idc(mut self, value: Level) -> Self {
		self.0.level_idc = value as u8;
		self
	}

	/// Crops output pictures by offsets in crop units (7.4.2.1.1).
	pub fn frame_crop_offsets(mut self, top: u32, bottom: u32, left: u32, right: u32) -> Self {
		self.1 = None;
		self.0.frame_cropping_flag = true;
		self.0.frame_crop_top_offset = top;
		self.0.frame_crop_bottom_offset = bottom;
		self.0.frame_crop_left_offset = left;
		self.0.frame_crop_right_offset = right;
		self
	}

	/// Crops output pictures by counts of luma samples.
	pub fn frame_crop(mut self, top: u32, bottom: u32, left: u32, right: u32) -> Self {
		self.0.frame_cropping_flag = true;
		self.1 = Some([top, bottom, left, right]);
		self
	}

	/// Sets the picture size in luma samples, cropping the coded macroblocks down to it.
	pub fn resolution(mut self, width: u32, height: u32) -> Self {
		const MB_SIZE: u32 = 16;

		// The macroblock counts the 16-bit fields hold.
		let mb_width = width.div_ceil(MB_SIZE).clamp(1, 1 << 16);
		let mb_height = height.div_ceil(MB_SIZE).clamp(1, 1 << 16);

		self.0.pic_width_in_mbs_minus1 = (mb_width - 1) as u16;
		self.0.pic_height_in_map_units_minus1 = (mb_height - 1) as u16;

		let compressed_width = mb_width * MB_SIZE;
		let compressed_height = mb_height * MB_SIZE;

		if compressed_width != width || compressed_height != height {
			let bottom = compressed_height.saturating_sub(height);
			self = self.frame_crop(0, bottom, 0, compressed_width.saturating_sub(width));
		}

		self
	}

	/// Sets `chroma_format_idc`.
	pub fn chroma_format_idc(mut self, value: u8) -> Self {
		self.0.chroma_format_idc = value;
		self
	}

	/// Sets `max_num_ref_frames`.
	pub fn max_num_ref_frames(mut self, value: u8) -> Self {
		self.0.max_num_ref_frames = value;
		self
	}

	/// Sets `frame_mbs_only_flag`.
	pub fn frame_mbs_only_flag(mut self, value: bool) -> Self {
		self.0.frame_mbs_only_flag = value;
		self
	}

	/// Sets `mb_adaptive_frame_field_flag`.
	pub fn mb_adaptive_frame_field_flag(mut self, value: bool) -> Self {
		self.0.mb_adaptive_frame_field_flag = value;
		self
	}

	/// Sets `seq_scaling_matrix_present_flag`.
	pub fn seq_scaling_matrix_present_flag(mut self, value: bool) -> Self {
		self.0.seq_scaling_matrix_present_flag = value;
		self
	}

	/// Sets `direct_8x8_inference_flag`.
	pub fn direct_8x8_inference_flag(mut self, value: bool) -> Self {
		self.0.direct_8x8_inference_flag = value;
		self
	}

	/// Adds a VUI with every optional part absent.
	pub fn vui_parameters_present(mut self) -> Self {
		if self.0.vui_parameters_present_flag {
			return self;
		}

		self.0.vui_parameters_present_flag = true;
		// Disable all options at default
		self.0.vui_parameters.aspect_ratio_info_present_flag = false;
		self.0.vui_parameters.overscan_info_present_flag = false;
		self.0.vui_parameters.video_signal_type_present_flag = false;
		self.0.vui_parameters.colour_description_present_flag = false;
		self.0.vui_parameters.chroma_loc_info_present_flag = false;
		self.0.vui_parameters.timing_info_present_flag = false;
		self.0.vui_parameters.nal_hrd_parameters_present_flag = false;
		self.0.vui_parameters.vcl_hrd_parameters_present_flag = false;
		self.0.vui_parameters.pic_struct_present_flag = false;
		self.0.vui_parameters.bitstream_restriction_flag = false;
		self
	}

	/// Sets the sample aspect ratio by its Table E-1 index.
	pub fn aspect_ratio_idc(mut self, value: u8) -> Self {
		self = self.vui_parameters_present();
		self.0.vui_parameters.aspect_ratio_info_present_flag = true;
		self.0.vui_parameters.aspect_ratio_idc = value;
		self
	}

	/// Sets an extended sample aspect ratio.
	pub fn sar_resolution(mut self, width: u16, height: u16) -> Self {
		self = self.aspect_ratio_idc(255);
		self.0.vui_parameters.sar_width = width;
		self.0.vui_parameters.sar_height = height;
		self
	}

	/// Sets the sample aspect ratio, by its Table E-1 index when it has one.
	pub fn aspect_ratio(self, width_ratio: u16, height_ratio: u16) -> Self {
		// H.264 Table E-1
		match (width_ratio, height_ratio) {
			(1, 1) => self.aspect_ratio_idc(1),
			(12, 11) => self.aspect_ratio_idc(2),
			(10, 11) => self.aspect_ratio_idc(3),
			(16, 11) => self.aspect_ratio_idc(4),
			(40, 33) => self.aspect_ratio_idc(5),
			(24, 11) => self.aspect_ratio_idc(6),
			(20, 11) => self.aspect_ratio_idc(7),
			(32, 11) => self.aspect_ratio_idc(8),
			(80, 33) => self.aspect_ratio_idc(9),
			(18, 11) => self.aspect_ratio_idc(10),
			(15, 11) => self.aspect_ratio_idc(11),
			(64, 33) => self.aspect_ratio_idc(12),
			(160, 99) => self.aspect_ratio_idc(13),
			(4, 3) => self.aspect_ratio_idc(14),
			(3, 2) => self.aspect_ratio_idc(15),
			(2, 1) => self.aspect_ratio_idc(16),

			_ => self.sar_resolution(width_ratio, height_ratio),
		}
	}

	/// Sets the VUI timing info.
	pub fn timing_info(mut self, num_units_in_tick: u32, time_scale: u32, fixed_frame_rate_flag: bool) -> Self {
		self = self.vui_parameters_present();
		self.0.vui_parameters.timing_info_present_flag = true;
		self.0.vui_parameters.num_units_in_tick = num_units_in_tick;
		self.0.vui_parameters.time_scale = time_scale;
		self.0.vui_parameters.fixed_frame_rate_flag = fixed_frame_rate_flag;
		self
	}

	/// Labels the stream's color space in the VUI.
	///
	/// `video_format` goes out as 5 (unspecified), the value a decoder infers
	/// when the field is absent, so this only adds the range and the color
	/// description.
	pub fn video_signal_type(
		mut self,
		full_range: bool,
		colour_primaries: u8,
		transfer_characteristics: u8,
		matrix_coefficients: u8,
	) -> Self {
		self = self.vui_parameters_present();
		self.0.vui_parameters.video_signal_type_present_flag = true;
		self.0.vui_parameters.video_format = 5;
		self.0.vui_parameters.video_full_range_flag = full_range;
		self.0.vui_parameters.colour_description_present_flag = true;
		self.0.vui_parameters.colour_primaries = colour_primaries;
		self.0.vui_parameters.transfer_characteristics = transfer_characteristics;
		self.0.vui_parameters.matrix_coefficients = matrix_coefficients;
		self
	}

	/// Adds the VUI bitstream restriction, at the values E.2.1 infers without it.
	pub fn bitstream_restrictions_present(mut self) -> Self {
		if self.0.vui_parameters.bitstream_restriction_flag {
			return self;
		}
		self = self.vui_parameters_present();
		// important to set these before setting the restriction flag as max_num_reorder_frames
		// only produces the default values we need when that flag is false
		// Without a known level (`level_idc` never set), this falls back to 0 reorder frames
		// and a DPB of 0, which E.2.1 does not infer; set the level first.
		self.0.vui_parameters.max_num_reorder_frames = self.0.max_num_reorder_frames().unwrap_or_default();
		self.0.vui_parameters.max_dec_frame_buffering = self.0.vui_parameters.max_num_reorder_frames;
		self.0.vui_parameters.bitstream_restriction_flag = true;
		// Set all restrictions to the defaults
		self.0.vui_parameters.motion_vectors_over_pic_boundaries_flag = true;
		self.0.vui_parameters.max_bytes_per_pic_denom = 2;
		self.0.vui_parameters.max_bits_per_mb_denom = 1;
		self.0.vui_parameters.log2_max_mv_length_horizontal = 16;
		self.0.vui_parameters.log2_max_mv_length_vertical = 16;
		self
	}

	/// Sets `max_num_reorder_frames`.
	pub fn max_num_reorder_frames(mut self, value: u32) -> Self {
		self = self.bitstream_restrictions_present();
		self.0.vui_parameters.max_num_reorder_frames = value;
		self
	}

	/// Sets `max_dec_frame_buffering`.
	pub fn max_dec_frame_buffering(mut self, value: u32) -> Self {
		self = self.bitstream_restrictions_present();
		self.0.vui_parameters.max_dec_frame_buffering = value;
		self
	}

	/// Sets `log2_max_frame_num_minus4`.
	pub fn log2_max_frame_num_minus4(mut self, value: u8) -> Self {
		self.0.log2_max_frame_num_minus4 = value;
		self
	}

	/// Sets `MaxFrameNum`, a power of two from 16.
	pub fn max_frame_num(self, value: u32) -> Self {
		self.log2_max_frame_num_minus4((value.checked_ilog2().unwrap_or(0) as u8).saturating_sub(4))
	}

	/// Sets `pic_order_cnt_type`.
	pub fn pic_order_cnt_type(mut self, value: u8) -> Self {
		self.0.pic_order_cnt_type = value;
		self
	}

	/// Sets `log2_max_pic_order_cnt_lsb_minus4`.
	pub fn log2_max_pic_order_cnt_lsb_minus4(mut self, value: u8) -> Self {
		self.0.log2_max_pic_order_cnt_lsb_minus4 = value;
		self
	}

	/// Sets `MaxPicOrderCntLsb`, a power of two from 16.
	pub fn max_pic_order_cnt_lsb(self, value: u32) -> Self {
		self.log2_max_pic_order_cnt_lsb_minus4((value.checked_ilog2().unwrap_or(0) as u8).saturating_sub(4))
	}

	/// Sets `delta_pic_order_always_zero_flag`.
	pub fn delta_pic_order_always_zero_flag(mut self, value: bool) -> Self {
		self.0.delta_pic_order_always_zero_flag = value;
		self
	}

	/// Sets `bit_depth_chroma_minus8`.
	pub fn bit_depth_chroma_minus8(mut self, value: u8) -> Self {
		self.0.bit_depth_chroma_minus8 = value;
		self
	}

	/// Sets the chroma bit depth.
	pub fn bit_depth_chroma(self, value: u8) -> Self {
		self.bit_depth_chroma_minus8(value.saturating_sub(8))
	}

	/// Sets `bit_depth_luma_minus8`.
	pub fn bit_depth_luma_minus8(mut self, value: u8) -> Self {
		self.0.bit_depth_luma_minus8 = value;
		self
	}

	/// Sets the luma bit depth.
	pub fn bit_depth_luma(self, value: u8) -> Self {
		self.bit_depth_luma_minus8(value.saturating_sub(8))
	}

	/// Finishes the builder.
	pub fn build(mut self) -> Arc<Sps> {
		if let Some([top, bottom, left, right]) = self.1 {
			let (crop_unit_x, crop_unit_y) = self.0.crop_unit_x_y();
			self.0.frame_crop_top_offset = top / crop_unit_y;
			self.0.frame_crop_bottom_offset = bottom / crop_unit_y;
			self.0.frame_crop_left_offset = left / crop_unit_x;
			self.0.frame_crop_right_offset = right / crop_unit_x;
		}
		Arc::new(self.0)
	}
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// `hrd_parameters` (E.1.2).
pub struct Hrd {
	/// Plus 1 specifies the number of alternative CPB specifications in the
	/// bitstream. The value of `cpb_cnt_minus1` shall be in the range of 0 to 31,
	/// inclusive
	pub cpb_cnt_minus1: u8,
	/// Together with `bit_rate_value_minus1[ SchedSelIdx ]` specifies the
	/// maximum input bit rate of the `SchedSelIdx`-th CPB.
	pub bit_rate_scale: u8,
	/// Together with `cpb_size_value_minus1[ SchedSelIdx ]` specifies the CPB
	/// size of the SchedSelIdx-th CPB.
	pub cpb_size_scale: u8,

	/// `[ SchedSelIdx ]` (together with bit_rate_scale) specifies the maximum
	/// input bit rate for the SchedSelIdx-th CPB.
	pub bit_rate_value_minus1: [u32; 32],
	/// `[ SchedSelIdx ]` is used together with cpb_size_scale to specify the
	/// SchedSelIdx-th CPB size.
	pub cpb_size_value_minus1: [u32; 32],
	/// `[ SchedSelIdx ]` equal to 0 specifies that to decode this bitstream by
	/// the HRD using the `SchedSelIdx`-th CPB specification, the hypothetical
	/// stream delivery scheduler (HSS) operates in an intermittent bit rate
	/// mode. `cbr_flag[ SchedSelIdx ]` equal to 1 specifies that the HSS operates
	/// in a constant bit rate (CBR) mode
	pub cbr_flag: [bool; 32],

	/// Specifies the length in bits of the `initial_cpb_removal_delay[
	/// SchedSelIdx ]` and `initial_cpb_removal_delay_offset[ SchedSelIdx ]` syntax
	/// elements of the buffering period SEI message.
	pub initial_cpb_removal_delay_length_minus1: u8,
	/// Specifies the length in bits of the `cpb_removal_delay` syntax element.
	pub cpb_removal_delay_length_minus1: u8,
	/// Specifies the length in bits of the `dpb_output_delay` syntax element.
	pub dpb_output_delay_length_minus1: u8,
	/// If greater than 0, specifies the length in bits of the `time_offset`
	/// syntax element. `time_offset_length` equal to 0 specifies that the
	/// `time_offset` syntax element is not present
	pub time_offset_length: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// `vui_parameters` (E.1.1), with the values E.2.1 infers for absent elements.
pub struct Vui {
	/// Specifies whether `aspect_ratio_idc` is present.
	pub aspect_ratio_info_present_flag: bool,
	/// Specifies the value of the sample aspect ratio of the luma samples.
	/// Table E-1 shows the meaning of the code. When aspect_ratio_idc indicates
	/// Extended_SAR, the sample aspect ratio is represented by sar_width :
	/// sar_height. When the aspect_ratio_idc syntax element is not present,
	/// aspect_ratio_idc value shall be inferred to be equal to 0
	pub aspect_ratio_idc: u8,

	/* if aspect_ratio_idc == 255 */
	/// Indicates the horizontal size of the sample aspect ratio (in arbitrary
	/// units)
	pub sar_width: u16,
	/// Indicates the vertical size of the sample aspect ratio (in the same
	/// arbitrary units as sar_width).
	pub sar_height: u16,

	/// If true specifies that the overscan_appropriate_flag is present. Else,
	/// the preferred display method for the video signal is unspecified
	pub overscan_info_present_flag: bool,
	/* if overscan_info_present_flag */
	/// If true, indicates that the cropped decoded pictures output are suitable
	/// for display using overscan. Else, indicates that the cropped decoded
	/// pictures output contain visually important information in the entire
	/// region out to the edges of the cropping rectangle of the picture, such
	/// that the cropped decoded pictures output should not be displayed using
	/// overscan.
	pub overscan_appropriate_flag: bool,

	/// Specifies that video_format, video_full_range_flag and
	/// colour_description_present_flag are present
	pub video_signal_type_present_flag: bool,
	/// Indicates the representation of the pictures as specified in Table E-2,
	/// before being coded in accordance with this Recommendation |
	/// International Standard. When the video_format syntax element is not
	/// present, video_format value shall be inferred to be equal to 5.
	pub video_format: u8,
	/// Indicates the black level and range of the luma and chroma signals as
	/// derived from E′Y, E′PB, and E′PR or E′ R, E′G, and E′B real-valued
	/// component signals.
	pub video_full_range_flag: bool,
	/// Specifies that colour_primaries, transfer_characteristics and
	/// matrix_coefficients are present.
	pub colour_description_present_flag: bool,
	/// Indicates the chromaticity coordinates of the source primaries as
	/// specified in Table E-3 in terms of the CIE 1931 definition of x and y as
	/// specified by ISO 11664-1.
	pub colour_primaries: u8,
	/// Retains same meaning as in the specification.
	pub transfer_characteristics: u8,
	/// Describes the matrix coefficients used in deriving luma and chroma
	/// signals from the green, blue, and red, or Y, Z, and X primaries, as
	/// specified in Table E-5.
	pub matrix_coefficients: u8,

	/// Specifies that chroma_sample_loc_type_top_field and
	/// chroma_sample_loc_type_bottom_field are present
	pub chroma_loc_info_present_flag: bool,
	/// Specify the location of chroma samples. See the spec for more details.
	pub chroma_sample_loc_type_top_field: u8,
	/// Specify the location of chroma samples. See the spec for more details.
	pub chroma_sample_loc_type_bottom_field: u8,

	/// Specifies that num_units_in_tick, time_scale and fixed_frame_rate_flag
	/// are present in the bitstream
	pub timing_info_present_flag: bool,
	/* if timing_info_present_flag */
	/// The number of time units of a clock operating at the frequency
	/// time_scale Hz that corresponds to one increment (called a clock tick) of
	/// a clock tick counter
	pub num_units_in_tick: u32,
	/// The number of time units that pass in one second. For example, a time
	/// coordinate system that measures time using a 27 MHz clock has a
	/// time_scale of 27 000 000. time_scale shall be greater than 0.
	pub time_scale: u32,
	/// Retains the same meaning as the specification.
	pub fixed_frame_rate_flag: bool,

	/// Specifies that NAL HRD parameters (pertaining to Type II bitstream
	/// conformance) are present.
	pub nal_hrd_parameters_present_flag: bool,
	/* if nal_hrd_parameters_present_flag */
	/// The NAL HRD parameters
	pub nal_hrd_parameters: Hrd,
	/// Specifies that VCL HRD parameters (pertaining to all bitstream
	/// conformance) are present.
	pub vcl_hrd_parameters_present_flag: bool,
	/* if vcl_hrd_parameters_present_flag */
	/// The VCL HRD parameters
	pub vcl_hrd_parameters: Hrd,

	/// Specifies the HRD operational mode as specified in Annex C.
	pub low_delay_hrd_flag: bool,

	/// Specifies that picture timing SEI messages (clause D.2.3) are present
	/// that include the pic_struct syntax element.
	pub pic_struct_present_flag: bool,

	/// Specifies that the following coded video sequence bitstream restriction
	/// parameters are present
	pub bitstream_restriction_flag: bool,
	/*  if bitstream_restriction_flag */
	/// If false, indicates that no sample outside the picture boundaries and no
	/// sample at a fractional sample position for which the sample value is
	/// derived using one or more samples outside the picture boundaries is used
	/// for inter prediction of any sample. If true, indicates that one or more
	/// samples outside picture boundaries may be used in inter prediction. When
	/// the motion_vectors_over_pic_boundaries_flag syntax element is not
	/// present, motion_vectors_over_pic_boundaries_flag value shall be inferred
	/// to be true.
	pub motion_vectors_over_pic_boundaries_flag: bool,
	/// Indicates a number of bytes not exceeded by the sum of the sizes of the
	/// VCL NAL units associated with any coded picture in the coded video
	/// sequence.
	pub max_bytes_per_pic_denom: u32,
	/// Indicates an upper bound for the number of coded bits of
	/// macroblock_layer( ) data for any macroblock in any picture of the coded
	/// video sequence
	pub max_bits_per_mb_denom: u32,
	/// Retains the same meaning as the specification.
	pub log2_max_mv_length_horizontal: u32,
	/// Retains the same meaning as the specification.
	pub log2_max_mv_length_vertical: u32,
	/// Indicates an upper bound for the number of frames buffers, in the
	/// decoded picture buffer (DPB), that are required for storing frames,
	/// complementary field pairs, and non-paired fields before output. It is a
	/// requirement of bitstream conformance that the maximum number of frames,
	/// complementary field pairs, or non-paired fields that precede any frame,
	/// complementary field pair, or non-paired field in the coded video
	/// sequence in decoding order and follow it in output order shall be less
	/// than or equal to max_num_reorder_frames. The value of
	/// max_num_reorder_frames shall be in the range of 0 to
	/// max_dec_frame_buffering, inclusive.
	///
	/// When the max_num_reorder_frames syntax element is not present, the value
	/// of max_num_reorder_frames value shall be inferred as follows:
	/// If profile_idc is equal to 44, 86, 100, 110, 122, or 244 and
	/// constraint_set3_flag is equal to 1, the value of max_num_reorder_frames
	/// shall be inferred to be equal to 0.
	///
	/// Otherwise (profile_idc is not equal to 44, 86, 100, 110, 122, or 244 or
	/// constraint_set3_flag is equal to 0), the value of max_num_reorder_frames
	/// shall be inferred to be equal to MaxDpbFrames.
	pub max_num_reorder_frames: u32,
	/// Specifies the required size of the HRD decoded picture buffer (DPB) in
	/// units of frame buffers. It is a requirement of bitstream conformance
	/// that the coded video sequence shall not require a decoded picture buffer
	/// with size of more than Max( 1, max_dec_frame_buffering ) frame buffers
	/// to enable the output of decoded pictures at the output times specified
	/// by dpb_output_delay of the picture timing SEI messages. The value of
	/// max_dec_frame_buffering shall be greater than or equal to
	/// max_num_ref_frames. An upper bound for the value of
	/// max_dec_frame_buffering is specified by the level limits in clauses
	/// A.3.1, A.3.2, G.10.2.1, and H.10.2.
	///
	/// When the max_dec_frame_buffering syntax element is not present, the
	/// value of max_dec_frame_buffering shall be inferred as follows:
	///
	/// If profile_idc is equal to 44, 86, 100, 110, 122, or 244 and
	/// constraint_set3_flag is equal to 1, the value of max_dec_frame_buffering
	/// shall be inferred to be equal to 0.
	///
	/// Otherwise (profile_idc is not equal to 44, 86, 100, 110, 122, or 244 or
	/// constraint_set3_flag is equal to 0), the value of
	/// max_dec_frame_buffering shall be inferred to be equal to MaxDpbFrames.
	pub max_dec_frame_buffering: u32,
}

impl Default for Vui {
	fn default() -> Self {
		Self {
			aspect_ratio_info_present_flag: Default::default(),
			aspect_ratio_idc: Default::default(),
			sar_width: Default::default(),
			sar_height: Default::default(),
			overscan_info_present_flag: Default::default(),
			overscan_appropriate_flag: Default::default(),
			video_signal_type_present_flag: Default::default(),
			video_format: 5,
			video_full_range_flag: Default::default(),
			colour_description_present_flag: Default::default(),
			colour_primaries: 2,
			transfer_characteristics: 2,
			matrix_coefficients: 2,
			chroma_loc_info_present_flag: Default::default(),
			chroma_sample_loc_type_top_field: Default::default(),
			chroma_sample_loc_type_bottom_field: Default::default(),
			timing_info_present_flag: Default::default(),
			num_units_in_tick: Default::default(),
			time_scale: Default::default(),
			fixed_frame_rate_flag: Default::default(),
			nal_hrd_parameters_present_flag: Default::default(),
			nal_hrd_parameters: Default::default(),
			vcl_hrd_parameters_present_flag: Default::default(),
			vcl_hrd_parameters: Default::default(),
			low_delay_hrd_flag: Default::default(),
			pic_struct_present_flag: Default::default(),
			bitstream_restriction_flag: Default::default(),
			motion_vectors_over_pic_boundaries_flag: Default::default(),
			max_bytes_per_pic_denom: Default::default(),
			max_bits_per_mb_denom: Default::default(),
			log2_max_mv_length_horizontal: Default::default(),
			log2_max_mv_length_vertical: Default::default(),
			max_num_reorder_frames: Default::default(),
			max_dec_frame_buffering: Default::default(),
		}
	}
}

/// A H264 Picture Parameter Set. A syntax structure containing syntax elements
/// that apply to zero or more entire coded pictures as determined by the
/// `pic_parameter_set_id` syntax element found in each slice header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pps {
	/// Identifies the picture parameter set that is referred to in the slice header.
	pub pic_parameter_set_id: u8,

	/// Selects the entropy decoding method to be applied for the syntax
	/// elements for which two descriptors appear in the syntax tables as
	/// follows: If `entropy_coding_mode_flag` is false, the method specified by
	/// the left descriptor in the syntax table is applied (Exp-Golomb coded,
	/// see clause 9.1 or CAVLC, see clause 9.2). Otherwise
	/// (`entropy_coding_mode_flag` is true), the method specified by the right
	/// descriptor in the syntax table is applied (CABAC, see clause 9.3).
	pub entropy_coding_mode_flag: bool,

	/// If true, specifies that the syntax elements delta_pic_order_cnt_bottom
	/// (when `pic_order_cnt_type` is equal to 0) or `delta_pic_order_cnt[1]`
	/// (when `pic_order_cnt_type` is equal to 1), which are related to picture
	/// order counts for the bottom field of a coded frame, are present in the
	/// slice headers for coded frames as specified in clause 7.3.3. Otherwise,
	/// specifies that the syntax elements `delta_pic_order_cnt_bottom` and
	/// `delta_pic_order_cnt[1]` are not present in the slice headers.
	pub bottom_field_pic_order_in_frame_present_flag: bool,

	/// Plus 1 specifies the number of slice groups for a picture. When
	/// `num_slice_groups_minus1` is equal to 0, all slices of the picture
	/// belong to the same slice group. The allowed range of
	/// `num_slice_groups_minus1` is specified in Annex A.
	pub num_slice_groups_minus1: u32,

	/// Specifies how `num_ref_idx_l0_active_minus1` is inferred for P, SP, and
	/// B slices with `num_ref_idx_active_override_flag` not set.
	pub num_ref_idx_l0_default_active_minus1: u8,

	/// Specifies how `num_ref_idx_l1_active_minus1` is inferred for B slices
	/// with `num_ref_idx_active_override_flag` not set.
	pub num_ref_idx_l1_default_active_minus1: u8,

	/// If not set, specifies that the default weighted prediction shall be
	/// applied to P and SP slices. If set, specifies that explicit weighted
	/// prediction shall be applied to P and SP slices.
	pub weighted_pred_flag: bool,

	/// `weighted_bipred_idc` equal to 0 specifies that the default weighted
	/// prediction shall be applied to B slices. `weighted_bipred_idc` equal to
	/// 1 specifies that explicit weighted prediction shall be applied to B
	/// slices. `weighted_bipred_idc` equal to 2 specifies that implicit
	/// weighted prediction shall be applied to B slices
	pub weighted_bipred_idc: u8,

	/// Specifies the initial value minus 26 of SliceQPY for each slice. The
	/// initial value is modified at the slice layer when a non-zero value of
	/// `slice_qp_delta` is decoded, and is modified further when a non-zero
	/// value of `mb_qp_delta` is decoded at the macroblock layer.
	pub pic_init_qp_minus26: i8,

	/// Specifies the initial value minus 26 of SliceQSY for all macroblocks in
	/// SP or SI slices. The initial value is modified at the slice layer when a
	/// non-zero value of `slice_qs_delta` is decoded.
	pub pic_init_qs_minus26: i8,

	/// Specifies the offset that shall be added to QP Y and QSY for addressing
	/// the table of QPC values for the Cb chroma component.
	pub chroma_qp_index_offset: i8,

	/// If set, specifies that a set of syntax elements controlling the
	/// characteristics of the deblocking filter is present in the slice header.
	/// If not set, specifies that the set of syntax elements controlling the
	/// characteristics of the deblocking filter is not present in the slice
	/// headers and their inferred values are in effect.
	pub deblocking_filter_control_present_flag: bool,

	/// If not set, specifies that intra prediction allows usage of residual
	/// data and decoded samples of neighbouring macroblocks coded using Inter
	/// macroblock prediction modes for the prediction of macroblocks coded
	/// using Intra macroblock prediction modes. If set, specifies constrained
	/// intra prediction, in which case prediction of macroblocks coded using
	/// Intra macroblock prediction modes only uses residual data and decoded
	/// samples from I or SI macroblock types.
	pub constrained_intra_pred_flag: bool,

	/// If not set, specifies that the `redundant_pic_cnt` syntax element is not
	/// present in slice headers, coded slice data partition B NAL units, and
	/// coded slice data partition C NAL units that refer (either directly or by
	/// association with a corresponding coded slice data partition A NAL unit)
	/// to the picture parameter set. If set, specifies that the
	/// `redundant_pic_cnt` syntax element is present in all slice headers,
	/// coded slice data partition B NAL units, and coded slice data partition C
	/// NAL units that refer (either directly or by association with a
	/// corresponding coded slice data partition A NAL unit) to the picture
	/// parameter set.
	pub redundant_pic_cnt_present_flag: bool,

	/// If set, specifies that the 8x8 transform decoding process may be in use
	/// (see clause 8.5). If not set, specifies that the 8x8 transform decoding
	/// process is not in use.
	pub transform_8x8_mode_flag: bool,

	///  If set, specifies that parameters are present to modify the scaling
	///  lists specified in the sequence parameter set. If not set, specifies
	///  that the scaling lists used for the picture shall be inferred to be
	///  equal to those specified by the sequence parameter set.
	pub pic_scaling_matrix_present_flag: bool,

	/// 4x4 Scaling list as read with 7.3.2.1.1.1
	pub scaling_lists_4x4: [[u8; 16]; 6],
	/// 8x8 Scaling list as read with 7.3.2.1.1.1
	pub scaling_lists_8x8: [[u8; 64]; 6],

	/// Specifies the offset that shall be added to QPY and QSY for addressing
	/// the table of QPC values for the Cr chroma component. When
	/// `second_chroma_qp_index_offset` is not present, it shall be inferred to be
	/// equal to `chroma_qp_index_offset`.
	pub second_chroma_qp_index_offset: i8,

	/// The SPS referenced by this PPS.
	pub sps: Arc<Sps>,
}

/// Builds a [`Pps`] for an encoder.
pub struct PpsBuilder(Pps);

impl PpsBuilder {
	/// Starts a PPS that uses `sps`, with every other field zero.
	pub fn new(sps: Arc<Sps>) -> Self {
		PpsBuilder(Pps {
			pic_parameter_set_id: 0,
			entropy_coding_mode_flag: false,
			bottom_field_pic_order_in_frame_present_flag: false,
			num_slice_groups_minus1: 0,
			num_ref_idx_l0_default_active_minus1: 0,
			num_ref_idx_l1_default_active_minus1: 0,
			weighted_pred_flag: false,
			weighted_bipred_idc: 0,
			pic_init_qp_minus26: 0,
			pic_init_qs_minus26: 0,
			chroma_qp_index_offset: 0,
			deblocking_filter_control_present_flag: false,
			constrained_intra_pred_flag: false,
			redundant_pic_cnt_present_flag: false,
			transform_8x8_mode_flag: false,
			pic_scaling_matrix_present_flag: false,
			scaling_lists_4x4: [[0; 16]; 6],
			scaling_lists_8x8: [[0; 64]; 6],
			second_chroma_qp_index_offset: 0,
			sps,
		})
	}

	/// Sets `pic_parameter_set_id`.
	pub fn pic_parameter_set_id(mut self, value: u8) -> Self {
		self.0.pic_parameter_set_id = value;
		self
	}

	/// Sets `pic_init_qp_minus26`.
	pub fn pic_init_qp_minus26(mut self, value: i8) -> Self {
		self.0.pic_init_qp_minus26 = value;
		self
	}

	/// Sets the initial slice QP.
	pub fn pic_init_qp(self, value: u8) -> Self {
		self.pic_init_qp_minus26((i16::from(value) - 26).clamp(-26, 25) as i8)
	}

	/// Sets `entropy_coding_mode_flag`.
	pub fn entropy_coding_mode_flag(mut self, value: bool) -> Self {
		self.0.entropy_coding_mode_flag = value;
		self
	}

	/// Sets `transform_8x8_mode_flag`.
	pub fn transform_8x8_mode_flag(mut self, value: bool) -> Self {
		self.0.transform_8x8_mode_flag = value;
		self
	}

	/// Sets `deblocking_filter_control_present_flag`.
	pub fn deblocking_filter_control_present_flag(mut self, value: bool) -> Self {
		self.0.deblocking_filter_control_present_flag = value;
		self
	}

	/// Sets `num_ref_idx_l0_default_active_minus1`.
	pub fn num_ref_idx_l0_default_active_minus1(mut self, value: u8) -> Self {
		self.0.num_ref_idx_l0_default_active_minus1 = value;
		self
	}

	/// Sets `num_ref_idx_l0_default_active_minus1` from the count.
	pub fn num_ref_idx_l0_default_active(self, value: u8) -> Self {
		self.num_ref_idx_l0_default_active_minus1(value.saturating_sub(1))
	}

	/// Sets `num_ref_idx_l1_default_active_minus1`.
	pub fn num_ref_idx_l1_default_active_minus1(mut self, value: u8) -> Self {
		self.0.num_ref_idx_l1_default_active_minus1 = value;
		self
	}

	/// Sets `num_ref_idx_l1_default_active_minus1` from the count.
	pub fn num_ref_idx_l1_default_active(self, value: u8) -> Self {
		self.num_ref_idx_l1_default_active_minus1(value.saturating_sub(1))
	}

	/// Finishes the builder.
	pub fn build(self) -> Arc<Pps> {
		Arc::new(self.0)
	}
}

/// Parses slice headers against the parameter sets seen so far, keeping the last of each id.
///
/// Clones share the parameter sets they hold.
#[derive(Clone, Debug, Default)]
pub struct Parser {
	active_spses: BTreeMap<u8, Arc<Sps>>,
	/// Each PPS with its payload, to parse again when the SPS it names changes.
	active_ppses: BTreeMap<u8, (Arc<[u8]>, Arc<Pps>)>,
}

impl Parser {
	fn fill_default_scaling_list_4x4(scaling_list4x4: &mut [u8; 16], i: usize) {
		// See table 7.2 in the spec.
		if i < 3 {
			*scaling_list4x4 = DEFAULT_4X4_INTRA;
		} else {
			*scaling_list4x4 = DEFAULT_4X4_INTER;
		}
	}

	fn fill_default_scaling_list_8x8(scaling_list8x8: &mut [u8; 64], i: usize) {
		if i.is_multiple_of(2) {
			*scaling_list8x8 = DEFAULT_8X8_INTRA;
		} else {
			*scaling_list8x8 = DEFAULT_8X8_INTER;
		}
	}

	fn fill_fallback_scaling_list_4x4(
		scaling_list4x4: &mut [[u8; 16]; 6],
		i: usize,
		default_scaling_list_intra: &[u8; 16],
		default_scaling_list_inter: &[u8; 16],
	) {
		// See table 7.2 in the spec.
		// Callers pass `i` below 6.
		scaling_list4x4[i] = match i {
			0 => *default_scaling_list_intra,
			3 => *default_scaling_list_inter,
			_ => scaling_list4x4[i - 1],
		}
	}

	fn fill_fallback_scaling_list_8x8(
		scaling_list8x8: &mut [[u8; 64]; 6],
		i: usize,
		default_scaling_list_intra: &[u8; 64],
		default_scaling_list_inter: &[u8; 64],
	) {
		// See table 7.2 in the spec.
		// Callers pass `i` below 6.
		scaling_list8x8[i] = match i {
			0 => *default_scaling_list_intra,
			1 => *default_scaling_list_inter,
			_ => scaling_list8x8[i - 2],
		}
	}

	fn fill_scaling_list_flat(scaling_list4x4: &mut [[u8; 16]; 6], scaling_list8x8: &mut [[u8; 64]; 6]) {
		// (7-8) in the spec.
		for outer in scaling_list4x4 {
			outer.fill(16);
		}

		// (7-9) in the spec.
		for outer in scaling_list8x8 {
			outer.fill(16);
		}
	}

	fn parse_scaling_list<U: AsMut<[u8]>>(
		r: &mut BitReader,
		scaling_list: &mut U,
		use_default: &mut bool,
	) -> Result<()> {
		// 7.3.2.1.1.1
		let mut last_scale = 8u8;
		let mut next_scale = 8u8;

		for j in 0..scaling_list.as_mut().len() {
			if next_scale != 0 {
				// 7.4.2.1.1.1 bounds it, which keeps the sum below from overflowing.
				let delta_scale = r.read_se_bounded::<i32>(-128, 127)?;
				next_scale = ((last_scale as i32 + delta_scale + 256) % 256) as u8;
				*use_default = j == 0 && next_scale == 0;
				if *use_default {
					return Ok(());
				}
			}

			scaling_list.as_mut()[j] = if next_scale == 0 { last_scale } else { next_scale };

			last_scale = scaling_list.as_mut()[j];
		}

		Ok(())
	}

	fn parse_sps_scaling_lists(r: &mut BitReader, sps: &mut Sps) -> Result<()> {
		let scaling_lists4x4 = &mut sps.scaling_lists_4x4;
		let scaling_list8x8 = &mut sps.scaling_lists_8x8;

		// Parse scaling_list4x4
		for i in 0..6 {
			let seq_scaling_list_present_flag = r.read_bit()?;
			if seq_scaling_list_present_flag {
				let mut use_default = false;

				Parser::parse_scaling_list(r, &mut scaling_lists4x4[i], &mut use_default)?;

				if use_default {
					Parser::fill_default_scaling_list_4x4(&mut scaling_lists4x4[i], i);
				}
			} else {
				Parser::fill_fallback_scaling_list_4x4(scaling_lists4x4, i, &DEFAULT_4X4_INTRA, &DEFAULT_4X4_INTER);
			}
		}

		// Parse scaling_list8x8
		let num_8x8 = if sps.chroma_format_idc != 3 { 2 } else { 6 };
		for i in 0..num_8x8 {
			let seq_scaling_list_present_flag = r.read_bit()?;
			if seq_scaling_list_present_flag {
				let mut use_default = false;
				Parser::parse_scaling_list(r, &mut scaling_list8x8[i], &mut use_default)?;

				if use_default {
					Parser::fill_default_scaling_list_8x8(&mut scaling_list8x8[i], i);
				}
			} else {
				Parser::fill_fallback_scaling_list_8x8(scaling_list8x8, i, &DEFAULT_8X8_INTRA, &DEFAULT_8X8_INTER);
			}
		}
		Ok(())
	}

	fn parse_pps_scaling_lists(r: &mut BitReader, pps: &mut Pps, sps: &Sps) -> Result<()> {
		let scaling_lists4x4 = &mut pps.scaling_lists_4x4;
		let scaling_lists8x8 = &mut pps.scaling_lists_8x8;

		for i in 0..6 {
			let pic_scaling_list_present_flag = r.read_bit()?;
			if pic_scaling_list_present_flag {
				let mut use_default = false;

				Parser::parse_scaling_list(r, &mut scaling_lists4x4[i], &mut use_default)?;

				if use_default {
					Parser::fill_default_scaling_list_4x4(&mut scaling_lists4x4[i], i);
				}
			} else if !sps.seq_scaling_matrix_present_flag {
				// Table 7-2: Fallback rule A
				Parser::fill_fallback_scaling_list_4x4(scaling_lists4x4, i, &DEFAULT_4X4_INTRA, &DEFAULT_4X4_INTER);
			} else {
				// Table 7-2: Fallback rule B
				Parser::fill_fallback_scaling_list_4x4(
					scaling_lists4x4,
					i,
					&sps.scaling_lists_4x4[0],
					&sps.scaling_lists_4x4[3],
				);
			}
		}

		if pps.transform_8x8_mode_flag {
			let num8x8 = if sps.chroma_format_idc != 3 { 2 } else { 6 };

			for i in 0..num8x8 {
				let pic_scaling_list_present_flag = r.read_bit()?;
				if pic_scaling_list_present_flag {
					let mut use_default = false;

					Parser::parse_scaling_list(r, &mut scaling_lists8x8[i], &mut use_default)?;

					if use_default {
						Parser::fill_default_scaling_list_8x8(&mut scaling_lists8x8[i], i);
					}
				} else if !sps.seq_scaling_matrix_present_flag {
					// Table 7-2: Fallback rule A
					Parser::fill_fallback_scaling_list_8x8(scaling_lists8x8, i, &DEFAULT_8X8_INTRA, &DEFAULT_8X8_INTER);
				} else {
					// Table 7-2: Fallback rule B
					Parser::fill_fallback_scaling_list_8x8(
						scaling_lists8x8,
						i,
						&sps.scaling_lists_8x8[0],
						&sps.scaling_lists_8x8[1],
					);
				}
			}
		}

		Ok(())
	}

	fn parse_hrd(r: &mut BitReader, hrd: &mut Hrd) -> Result<()> {
		hrd.cpb_cnt_minus1 = r.read_ue_max(31)?;
		hrd.bit_rate_scale = r.read_bits(4)?;
		hrd.cpb_size_scale = r.read_bits(4)?;

		for sched_sel_idx in 0..=usize::from(hrd.cpb_cnt_minus1) {
			hrd.bit_rate_value_minus1[sched_sel_idx] = r.read_ue()?;
			hrd.cpb_size_value_minus1[sched_sel_idx] = r.read_ue()?;
			hrd.cbr_flag[sched_sel_idx] = r.read_bit()?;
		}

		hrd.initial_cpb_removal_delay_length_minus1 = r.read_bits(5)?;
		hrd.cpb_removal_delay_length_minus1 = r.read_bits(5)?;
		hrd.dpb_output_delay_length_minus1 = r.read_bits(5)?;
		hrd.time_offset_length = r.read_bits(5)?;
		Ok(())
	}

	fn parse_vui(r: &mut BitReader, sps: &mut Sps) -> Result<()> {
		let level_dpb_frames = sps.level_dpb_frames();
		let max_num_ref_frames = sps.max_num_ref_frames;
		let vui = &mut sps.vui_parameters;

		vui.aspect_ratio_info_present_flag = r.read_bit()?;
		if vui.aspect_ratio_info_present_flag {
			vui.aspect_ratio_idc = r.read_bits(8)?;
			if vui.aspect_ratio_idc == 255 {
				vui.sar_width = r.read_bits(16)?;
				vui.sar_height = r.read_bits(16)?;
			}
		}

		vui.overscan_info_present_flag = r.read_bit()?;
		if vui.overscan_info_present_flag {
			vui.overscan_appropriate_flag = r.read_bit()?;
		}

		vui.video_signal_type_present_flag = r.read_bit()?;
		if vui.video_signal_type_present_flag {
			vui.video_format = r.read_bits(3)?;
			vui.video_full_range_flag = r.read_bit()?;
			vui.colour_description_present_flag = r.read_bit()?;
			if vui.colour_description_present_flag {
				vui.colour_primaries = r.read_bits(8)?;
				vui.transfer_characteristics = r.read_bits(8)?;
				vui.matrix_coefficients = r.read_bits(8)?;
			}
		}

		vui.chroma_loc_info_present_flag = r.read_bit()?;
		if vui.chroma_loc_info_present_flag {
			vui.chroma_sample_loc_type_top_field = r.read_ue_max(5)?;
			vui.chroma_sample_loc_type_bottom_field = r.read_ue_max(5)?;
		}

		vui.timing_info_present_flag = r.read_bit()?;
		if vui.timing_info_present_flag {
			// E.2.1 requires both above zero.
			vui.num_units_in_tick = r.read_bits(32)?;
			if vui.num_units_in_tick == 0 {
				return Err(Error::Invalid("num_units_in_tick"));
			}

			vui.time_scale = r.read_bits(32)?;
			if vui.time_scale == 0 {
				return Err(Error::Invalid("time_scale"));
			}

			vui.fixed_frame_rate_flag = r.read_bit()?;
		}

		vui.nal_hrd_parameters_present_flag = r.read_bit()?;
		if vui.nal_hrd_parameters_present_flag {
			Parser::parse_hrd(r, &mut vui.nal_hrd_parameters)?;
		}

		vui.vcl_hrd_parameters_present_flag = r.read_bit()?;
		if vui.vcl_hrd_parameters_present_flag {
			Parser::parse_hrd(r, &mut vui.vcl_hrd_parameters)?;
		}

		if vui.nal_hrd_parameters_present_flag || vui.vcl_hrd_parameters_present_flag {
			vui.low_delay_hrd_flag = r.read_bit()?;
		}

		vui.pic_struct_present_flag = r.read_bit()?;
		vui.bitstream_restriction_flag = r.read_bit()?;

		if vui.bitstream_restriction_flag {
			vui.motion_vectors_over_pic_boundaries_flag = r.read_bit()?;
			vui.max_bytes_per_pic_denom = r.read_ue_max(16)?;
			vui.max_bits_per_mb_denom = r.read_ue_max(16)?;
			vui.log2_max_mv_length_horizontal = r.read_ue_max(16)?;
			vui.log2_max_mv_length_vertical = r.read_ue_max(16)?;
			vui.max_num_reorder_frames = r.read_ue()?;
			vui.max_dec_frame_buffering = r.read_ue()?;

			// E.2.1: max_num_ref_frames <= max_dec_frame_buffering <= MaxDpbFrames, and
			// max_num_reorder_frames <= max_dec_frame_buffering.
			let max = level_dpb_frames.map_or(u32::MAX, |max| max as u32);
			let min = u32::from(max_num_ref_frames);
			if !(min..=max).contains(&vui.max_dec_frame_buffering) {
				return Err(Error::Range {
					value: vui.max_dec_frame_buffering.into(),
					min: min.into(),
					max: max.into(),
				});
			}
			if vui.max_num_reorder_frames > vui.max_dec_frame_buffering {
				return Err(Error::Range {
					value: vui.max_num_reorder_frames.into(),
					min: 0,
					max: vui.max_dec_frame_buffering.into(),
				});
			}
		}

		Ok(())
	}

	/// Parses an SPS and keeps it under its id, replacing any earlier one that differs.
	///
	/// A PPS names its SPS by id (7.4.1.2.1), so [`Parser::parse_slice_header`] parses a PPS
	/// again when the SPS it names has changed since.
	pub fn parse_sps(&mut self, nalu: &Nalu) -> Result<&Arc<Sps>> {
		let sps = Sps::parse(nalu.as_ref())?;
		let key = sps.seq_parameter_set_id;
		// An unchanged SPS keeps its `Arc`, which marks the PPSes parsed against it current.
		if self.active_spses.get(&key).is_none_or(|old| **old != sps) {
			self.active_spses.insert(key, Arc::new(sps));
		}
		Ok(&self.active_spses[&key])
	}

	/// The PPS under `pps_id`, parsed again against the SPS it names if that SPS changed since,
	/// and dropped if it no longer parses.
	fn current_pps(&mut self, pps_id: u8) -> Result<Arc<Pps>> {
		let (payload, pps) = self.active_ppses.get(&pps_id).ok_or(Error::MissingPps(pps_id))?;
		let sps_id = pps.sps.seq_parameter_set_id;
		if self
			.active_spses
			.get(&sps_id)
			.is_some_and(|sps| Arc::ptr_eq(sps, &pps.sps))
		{
			return Ok(Arc::clone(pps));
		}

		let payload = Arc::clone(payload);
		match self.read_pps(&payload) {
			Ok(pps) => {
				let pps = Arc::new(pps);
				self.active_ppses.insert(pps_id, (payload, Arc::clone(&pps)));
				Ok(pps)
			}
			Err(err) => {
				self.active_ppses.remove(&pps_id);
				Err(err)
			}
		}
	}

	/// Reads an SPS RBSP, its VUI too when `vui` is set.
	fn read_sps(r: &mut BitReader, vui: bool) -> Result<Sps> {
		let mut sps = Sps {
			profile_idc: r.read_bits(8)?,
			constraint_set0_flag: r.read_bit()?,
			constraint_set1_flag: r.read_bit()?,
			constraint_set2_flag: r.read_bit()?,
			constraint_set3_flag: r.read_bit()?,
			constraint_set4_flag: r.read_bit()?,
			constraint_set5_flag: r.read_bit()?,
			..Default::default()
		};

		// skip reserved_zero_2bits
		r.skip_bits(2)?;

		sps.level_idc = r.read_bits(8)?;
		sps.seq_parameter_set_id = r.read_ue_max(31)?;

		if codes_chroma_format(sps.profile_idc) {
			sps.chroma_format_idc = r.read_ue_max(3)?;
			if sps.chroma_format_idc == 3 {
				sps.separate_colour_plane_flag = r.read_bit()?;
			}

			sps.bit_depth_luma_minus8 = r.read_ue_max(6)?;
			sps.bit_depth_chroma_minus8 = r.read_ue_max(6)?;
			sps.qpprime_y_zero_transform_bypass_flag = r.read_bit()?;
			sps.seq_scaling_matrix_present_flag = r.read_bit()?;

			if sps.seq_scaling_matrix_present_flag {
				Parser::parse_sps_scaling_lists(r, &mut sps)?;
			} else {
				Parser::fill_scaling_list_flat(&mut sps.scaling_lists_4x4, &mut sps.scaling_lists_8x8);
			}
		} else {
			sps.chroma_format_idc = 1;
			Parser::fill_scaling_list_flat(&mut sps.scaling_lists_4x4, &mut sps.scaling_lists_8x8);
		}

		sps.log2_max_frame_num_minus4 = r.read_ue_max(12)?;

		sps.pic_order_cnt_type = r.read_ue_max(2)?;

		if sps.pic_order_cnt_type == 0 {
			sps.log2_max_pic_order_cnt_lsb_minus4 = r.read_ue_max(12)?;
			sps.expected_delta_per_pic_order_cnt_cycle = 0;
		} else if sps.pic_order_cnt_type == 1 {
			sps.delta_pic_order_always_zero_flag = r.read_bit()?;
			sps.offset_for_non_ref_pic = r.read_se()?;
			sps.offset_for_top_to_bottom_field = r.read_se()?;
			sps.num_ref_frames_in_pic_order_cnt_cycle = r.read_ue_max(255)?;

			// (7-12) in the spec, which bounds only the order counts derived
			// from it, so it is kept wide: 255 `i32` offsets never overflow an `i64`.
			let mut offset_acc: i64 = 0;
			for i in 0..usize::from(sps.num_ref_frames_in_pic_order_cnt_cycle) {
				sps.offset_for_ref_frame[i] = r.read_se()?;
				offset_acc += i64::from(sps.offset_for_ref_frame[i]);
			}

			sps.expected_delta_per_pic_order_cnt_cycle = offset_acc;
		}

		sps.max_num_ref_frames = r.read_ue_max(DPB_MAX_SIZE as u32)?;
		sps.gaps_in_frame_num_value_allowed_flag = r.read_bit()?;
		sps.pic_width_in_mbs_minus1 = r.read_ue()?;
		sps.pic_height_in_map_units_minus1 = r.read_ue()?;
		sps.frame_mbs_only_flag = r.read_bit()?;

		if !sps.frame_mbs_only_flag {
			sps.mb_adaptive_frame_field_flag = r.read_bit()?;
		}

		sps.direct_8x8_inference_flag = r.read_bit()?;
		sps.frame_cropping_flag = r.read_bit()?;

		if sps.frame_cropping_flag {
			sps.frame_crop_left_offset = r.read_ue()?;
			sps.frame_crop_right_offset = r.read_ue()?;
			sps.frame_crop_top_offset = r.read_ue()?;
			sps.frame_crop_bottom_offset = r.read_ue()?;

			// Validate that cropping info is valid.
			let (crop_unit_x, crop_unit_y) = sps.crop_unit_x_y();

			let _ = sps
				.frame_crop_left_offset
				.checked_add(sps.frame_crop_right_offset)
				.and_then(|r| r.checked_mul(crop_unit_x))
				.and_then(|r| sps.width().checked_sub(r))
				.filter(|&visible| visible > 0)
				.ok_or(Error::Invalid("frame crop width"))?;

			let _ = sps
				.frame_crop_top_offset
				.checked_add(sps.frame_crop_bottom_offset)
				.and_then(|r| r.checked_mul(crop_unit_y))
				.and_then(|r| sps.height().checked_sub(r))
				.filter(|&visible| visible > 0)
				.ok_or(Error::Invalid("frame crop height"))?;
		}

		// A.3.1 item a: the frame fits the level's MaxFS.
		let frame_mbs = u64::from(sps.width() / 16) * u64::from(sps.height() / 16);
		if frame_mbs > sps.max_frame_size() {
			return Err(Error::Range {
				value: frame_mbs as i64,
				min: 1,
				max: sps.max_frame_size() as i64,
			});
		}

		sps.vui_parameters_present_flag = vui && r.read_bit()?;
		if sps.vui_parameters_present_flag {
			Parser::parse_vui(r, &mut sps)?;
		}

		Ok(sps)
	}

	/// Parses a PPS against the SPS it names and keeps it under its id, replacing any earlier one.
	pub fn parse_pps(&mut self, nalu: &Nalu) -> Result<&Arc<Pps>> {
		if nalu.header.type_ != NaluType::Pps {
			return Err(Error::NalType(nalu.header.type_));
		}

		let pps = self.read_pps(nalu.payload())?;
		let key = pps.pic_parameter_set_id;
		self.active_ppses.insert(key, (nalu.payload().into(), Arc::new(pps)));
		Ok(&self.active_ppses[&key].1)
	}

	/// Reads a PPS payload against the SPS it names.
	fn read_pps(&self, payload: &[u8]) -> Result<Pps> {
		let mut r = BitReader::ebsp(payload);
		let pic_parameter_set_id = r.read_ue_max(MAX_PPS_COUNT as u32 - 1)?;
		let seq_parameter_set_id = r.read_ue_max(MAX_SPS_COUNT as u32 - 1)?;
		let sps = self
			.get_sps(seq_parameter_set_id)
			.ok_or(Error::MissingSps(seq_parameter_set_id))?;
		let mut pps = Pps {
			pic_parameter_set_id,
			sps: Arc::clone(sps),
			scaling_lists_4x4: [[0; 16]; 6],
			scaling_lists_8x8: [[0; 64]; 6],
			entropy_coding_mode_flag: Default::default(),
			bottom_field_pic_order_in_frame_present_flag: Default::default(),
			num_slice_groups_minus1: Default::default(),
			num_ref_idx_l0_default_active_minus1: Default::default(),
			num_ref_idx_l1_default_active_minus1: Default::default(),
			weighted_pred_flag: Default::default(),
			weighted_bipred_idc: Default::default(),
			pic_init_qp_minus26: Default::default(),
			pic_init_qs_minus26: Default::default(),
			chroma_qp_index_offset: Default::default(),
			deblocking_filter_control_present_flag: Default::default(),
			constrained_intra_pred_flag: Default::default(),
			redundant_pic_cnt_present_flag: Default::default(),
			transform_8x8_mode_flag: Default::default(),
			second_chroma_qp_index_offset: Default::default(),
			pic_scaling_matrix_present_flag: Default::default(),
		};

		pps.entropy_coding_mode_flag = r.read_bit()?;
		pps.bottom_field_pic_order_in_frame_present_flag = r.read_bit()?;
		pps.num_slice_groups_minus1 = r.read_ue_max(7)?;

		if pps.num_slice_groups_minus1 > 0 {
			return Err(Error::Unsupported("slice groups"));
		}

		pps.num_ref_idx_l0_default_active_minus1 = r.read_ue_max(31)?;
		pps.num_ref_idx_l1_default_active_minus1 = r.read_ue_max(31)?;

		pps.weighted_pred_flag = r.read_bit()?;
		pps.weighted_bipred_idc = r.read_bits(2)?;
		if pps.weighted_bipred_idc > 2 {
			return Err(Error::Range {
				value: pps.weighted_bipred_idc.into(),
				min: 0,
				max: 2,
			});
		}

		let qp_bd_offset_y = i32::from(6 * (sps.bit_depth_luma_minus8));
		pps.pic_init_qp_minus26 = r.read_se_bounded(-(26 + qp_bd_offset_y), 25)?;
		pps.pic_init_qs_minus26 = r.read_se_bounded(-26, 25)?;

		pps.chroma_qp_index_offset = r.read_se_bounded(-12, 12)?;

		// When second_chroma_qp_index_offset is not present, it shall be
		// inferred to be equal to chroma_qp_index_offset.
		pps.second_chroma_qp_index_offset = pps.chroma_qp_index_offset;

		pps.deblocking_filter_control_present_flag = r.read_bit()?;
		pps.constrained_intra_pred_flag = r.read_bit()?;
		pps.redundant_pic_cnt_present_flag = r.read_bit()?;

		if r.has_more_rbsp_data() {
			pps.transform_8x8_mode_flag = r.read_bit()?;
			pps.pic_scaling_matrix_present_flag = r.read_bit()?;

			if pps.pic_scaling_matrix_present_flag {
				Parser::parse_pps_scaling_lists(&mut r, &mut pps, sps)?;
			}

			pps.second_chroma_qp_index_offset = r.read_se_bounded(-12, 12)?;
		}
		r.finish()?;

		if !pps.pic_scaling_matrix_present_flag {
			// If not set, specifies that the scaling lists used for the picture
			// shall be inferred to be equal to those specified by the sequence
			// parameter set. When pic_scaling_matrix_present_flag is not
			// present, it shall be inferred to be not set.
			pps.scaling_lists_4x4 = sps.scaling_lists_4x4;
			pps.scaling_lists_8x8 = sps.scaling_lists_8x8;
		}

		Ok(pps)
	}

	fn parse_ref_pic_list_modification(
		r: &mut BitReader,
		num_ref_idx_active_minus1: u8,
		ref_list_mods: &mut Vec<RefPicListModification>,
	) -> Result<()> {
		if num_ref_idx_active_minus1 >= 32 {
			return Err(Error::Range {
				value: num_ref_idx_active_minus1.into(),
				min: 0,
				max: 31,
			});
		}

		loop {
			let mut pic_num_mod = RefPicListModification {
				modification_of_pic_nums_idc: r.read_ue_max(3)?,
				..Default::default()
			};

			match pic_num_mod.modification_of_pic_nums_idc {
				0 | 1 => {
					pic_num_mod.abs_diff_pic_num_minus1 = r.read_ue()?;
				}

				2 => {
					pic_num_mod.long_term_pic_num = r.read_ue()?;
				}

				// 3 ends the list; read_ue_max(3) bounds it.
				_ => break,
			}

			// 7.4.3.1: at most num_ref_idx_lX_active_minus1 + 1 entries before the 3.
			if ref_list_mods.len() > usize::from(num_ref_idx_active_minus1) {
				return Err(Error::Invalid("too many ref_pic_list_modification entries"));
			}
			ref_list_mods.push(pic_num_mod);
		}

		Ok(())
	}

	fn parse_ref_pic_list_modifications(r: &mut BitReader, header: &mut SliceHeader) -> Result<()> {
		if !header.slice_type.is_i() && !header.slice_type.is_si() {
			header.ref_pic_list_modification_flag_l0 = r.read_bit()?;
			if header.ref_pic_list_modification_flag_l0 {
				Parser::parse_ref_pic_list_modification(
					r,
					header.num_ref_idx_l0_active_minus1,
					&mut header.ref_pic_list_modification_l0,
				)?;
			}
		}

		if header.slice_type.is_b() {
			header.ref_pic_list_modification_flag_l1 = r.read_bit()?;
			if header.ref_pic_list_modification_flag_l1 {
				Parser::parse_ref_pic_list_modification(
					r,
					header.num_ref_idx_l1_active_minus1,
					&mut header.ref_pic_list_modification_l1,
				)?;
			}
		}

		Ok(())
	}

	fn parse_pred_weight_table(r: &mut BitReader, sps: &Sps, header: &mut SliceHeader) -> Result<()> {
		let pt = &mut header.pred_weight_table;
		pt.luma_log2_weight_denom = r.read_ue_max(7)?;

		// When luma_weight_l0_flag is equal to 0, luma_weight_l0[i] shall be
		// inferred to be equal to 2 ^ luma_log2_weight_denom for
		// RefPicList0[i].
		let default_luma_weight = 1 << pt.luma_log2_weight_denom;
		for i in 0..=header.num_ref_idx_l0_active_minus1 {
			pt.luma_weight_l0[usize::from(i)] = default_luma_weight;
		}

		// When luma_weight_l1_flag is equal to 0, luma_weight_l1[i] shall be
		// inferred to be equal to 2 ^ luma_log2_weight_denom for
		// RefPicList1[i].
		if header.slice_type.is_b() {
			for i in 0..=header.num_ref_idx_l1_active_minus1 {
				pt.luma_weight_l1[usize::from(i)] = default_luma_weight;
			}
		}

		if sps.chroma_array_type() != 0 {
			pt.chroma_log2_weight_denom = r.read_ue_max(7)?;
			let default_chroma_weight = 1 << pt.chroma_log2_weight_denom;

			// When chroma_weight_l0_flag is equal to 0, chroma_weight_l0[i]
			// shall be inferred to be equal to 2 ^ chroma_log2_weight_denom for
			// RefPicList0[i].
			for i in 0..=header.num_ref_idx_l0_active_minus1 {
				pt.chroma_weight_l0[usize::from(i)][0] = default_chroma_weight;
				pt.chroma_weight_l0[usize::from(i)][1] = default_chroma_weight;
			}

			// When chroma_weight_l1_flag is equal to 0, chroma_weight_l1[i]
			// shall be inferred to be equal to 2 ^ chroma_log2_weight_denom for
			// RefPicList1[i].
			for i in 0..=header.num_ref_idx_l1_active_minus1 {
				pt.chroma_weight_l1[usize::from(i)][0] = default_chroma_weight;
				pt.chroma_weight_l1[usize::from(i)][1] = default_chroma_weight;
			}
		}

		for i in 0..=header.num_ref_idx_l0_active_minus1 {
			let luma_weight_l0_flag = r.read_bit()?;

			if luma_weight_l0_flag {
				pt.luma_weight_l0[usize::from(i)] = r.read_se_bounded(-128, 127)?;
				pt.luma_offset_l0[usize::from(i)] = r.read_se_bounded(-128, 127)?;
			}

			if sps.chroma_array_type() != 0 {
				let chroma_weight_l0_flag = r.read_bit()?;
				if chroma_weight_l0_flag {
					for j in 0..2 {
						pt.chroma_weight_l0[usize::from(i)][j] = r.read_se_bounded(-128, 127)?;
						pt.chroma_offset_l0[usize::from(i)][j] = r.read_se_bounded(-128, 127)?;
					}
				}
			}
		}

		if header.slice_type.is_b() {
			for i in 0..=header.num_ref_idx_l1_active_minus1 {
				let luma_weight_l1_flag = r.read_bit()?;

				if luma_weight_l1_flag {
					pt.luma_weight_l1[usize::from(i)] = r.read_se_bounded(-128, 127)?;
					pt.luma_offset_l1[usize::from(i)] = r.read_se_bounded(-128, 127)?;
				}

				if sps.chroma_array_type() != 0 {
					let chroma_weight_l1_flag = r.read_bit()?;
					if chroma_weight_l1_flag {
						for j in 0..2 {
							pt.chroma_weight_l1[usize::from(i)][j] = r.read_se_bounded(-128, 127)?;
							pt.chroma_offset_l1[usize::from(i)][j] = r.read_se_bounded(-128, 127)?;
						}
					}
				}
			}
		}

		Ok(())
	}

	fn parse_dec_ref_pic_marking(r: &mut BitReader, nalu: &Nalu, header: &mut SliceHeader) -> Result<()> {
		let rpm = &mut header.dec_ref_pic_marking;

		let num_bits_left = r.num_bits_left();
		if nalu.header.idr_pic_flag() {
			rpm.no_output_of_prior_pics_flag = r.read_bit()?;
			rpm.long_term_reference_flag = r.read_bit()?;
		} else {
			rpm.adaptive_ref_pic_marking_mode_flag = r.read_bit()?;

			if rpm.adaptive_ref_pic_marking_mode_flag {
				loop {
					let mut marking = RefPicMarkingInner::default();

					let mem_mgmt_ctrl_op = r.read_ue_max::<u8>(6)?;
					marking.memory_management_control_operation = mem_mgmt_ctrl_op;

					if mem_mgmt_ctrl_op == 0 {
						break;
					}

					if mem_mgmt_ctrl_op == 1 || mem_mgmt_ctrl_op == 3 {
						marking.difference_of_pic_nums_minus1 = r.read_ue()?;
					}

					if mem_mgmt_ctrl_op == 2 {
						marking.long_term_pic_num = r.read_ue()?;
					}

					if mem_mgmt_ctrl_op == 3 || mem_mgmt_ctrl_op == 6 {
						marking.long_term_frame_idx = r.read_ue()?;
					}

					if mem_mgmt_ctrl_op == 4 {
						marking.max_long_term_frame_idx = MaxLongTermFrameIdx::from_value_plus1(r.read_ue()?);
					}

					// 7.4.3.3: operations 4, 5, and 6 occur at most once, and 1, 2, and 3 each
					// name a distinct reference field, of which the DPB holds 2 * 16.
					let repeated = matches!(mem_mgmt_ctrl_op, 4..=6)
						&& rpm
							.inner
							.iter()
							.any(|m| m.memory_management_control_operation == mem_mgmt_ctrl_op);
					if repeated || rpm.inner.len() >= MAX_MMCO {
						return Err(Error::Invalid("too many memory_management_control_operation entries"));
					}
					rpm.inner.push(marking);
				}
			}
		}
		header.dec_ref_pic_marking_bit_size = num_bits_left - r.num_bits_left();

		Ok(())
	}

	/// Parses the header of a slice ([`NaluType::is_slice`]) against the PPS and SPS it names.
	pub fn parse_slice_header<'a>(&mut self, nalu: Nalu<'a>) -> Result<Slice<'a>> {
		if !nalu.header.type_.is_slice() {
			return Err(Error::NalType(nalu.header.type_));
		}

		let mut r = BitReader::ebsp(nalu.payload());

		let mut header = SliceHeader {
			first_mb_in_slice: r.read_ue()?,
			..Default::default()
		};

		let slice_type = r.read_ue_max::<u8>(9)? % 5;
		header.slice_type = SliceType::try_from(slice_type)?;

		header.pic_parameter_set_id = r.read_ue()?;

		let pps = self.current_pps(header.pic_parameter_set_id)?;
		let sps = &pps.sps;

		// 7.4.3: the first macroblock lies in the picture, and an IDR picture holds only I and
		// SI slices. A frame's macroblocks bound a field's and an MBAFF frame's addresses.
		let frame_mbs = (sps.width() / 16) * (sps.height() / 16);
		if header.first_mb_in_slice >= frame_mbs {
			return Err(Error::Range {
				value: header.first_mb_in_slice.into(),
				min: 0,
				max: i64::from(frame_mbs) - 1,
			});
		}
		if nalu.header.idr_pic_flag() && !header.slice_type.is_i() && !header.slice_type.is_si() {
			return Err(Error::Invalid("an IDR slice that is neither I nor SI"));
		}

		if sps.separate_colour_plane_flag {
			header.colour_plane_id = r.read_bits(2)?;
			if header.colour_plane_id > 2 {
				return Err(Error::Range {
					value: header.colour_plane_id.into(),
					min: 0,
					max: 2,
				});
			}
		}

		header.frame_num = r.read_bits(u32::from(sps.log2_max_frame_num_minus4) + 4)?;

		if !sps.frame_mbs_only_flag {
			header.field_pic_flag = r.read_bit()?;
			if header.field_pic_flag {
				header.bottom_field_flag = r.read_bit()?;
			}
		}

		if header.field_pic_flag {
			header.max_pic_num = 2 * sps.max_frame_num();
		} else {
			header.max_pic_num = sps.max_frame_num();
		}

		if nalu.header.idr_pic_flag() {
			header.idr_pic_id = r.read_ue_max(0xffff)?;
		}

		let num_bits_left = r.num_bits_left();
		if sps.pic_order_cnt_type == 0 {
			header.pic_order_cnt_lsb = r.read_bits(u32::from(sps.log2_max_pic_order_cnt_lsb_minus4) + 4)?;

			if pps.bottom_field_pic_order_in_frame_present_flag && !header.field_pic_flag {
				header.delta_pic_order_cnt_bottom = r.read_se()?;
			}
		}

		if sps.pic_order_cnt_type == 1 && !sps.delta_pic_order_always_zero_flag {
			header.delta_pic_order_cnt[0] = r.read_se()?;
			if pps.bottom_field_pic_order_in_frame_present_flag && !header.field_pic_flag {
				header.delta_pic_order_cnt[1] = r.read_se()?;
			}
		}
		header.pic_order_cnt_bit_size = num_bits_left - r.num_bits_left();

		if pps.redundant_pic_cnt_present_flag {
			header.redundant_pic_cnt = r.read_ue_max(127)?;
		}

		if header.slice_type.is_b() {
			header.direct_spatial_mv_pred_flag = r.read_bit()?;
		}

		if header.slice_type.is_p() || header.slice_type.is_sp() || header.slice_type.is_b() {
			header.num_ref_idx_active_override_flag = r.read_bit()?;
			if header.num_ref_idx_active_override_flag {
				header.num_ref_idx_l0_active_minus1 = r.read_ue()?;
				if header.slice_type.is_b() {
					header.num_ref_idx_l1_active_minus1 = r.read_ue()?;
				}
			} else {
				header.num_ref_idx_l0_active_minus1 = pps.num_ref_idx_l0_default_active_minus1;
				if header.slice_type.is_b() {
					header.num_ref_idx_l1_active_minus1 = pps.num_ref_idx_l1_default_active_minus1;
				}
			}
		}

		// 7.4.3: a field may use twice the references of a frame.
		let max = if header.field_pic_flag { 31 } else { 15 };
		let most = header
			.num_ref_idx_l0_active_minus1
			.max(header.num_ref_idx_l1_active_minus1);
		if most > max {
			return Err(Error::Range {
				value: most.into(),
				min: 0,
				max: max.into(),
			});
		}

		Parser::parse_ref_pic_list_modifications(&mut r, &mut header)?;

		if (pps.weighted_pred_flag && (header.slice_type.is_p() || header.slice_type.is_sp()))
			|| (pps.weighted_bipred_idc == 1 && header.slice_type.is_b())
		{
			Parser::parse_pred_weight_table(&mut r, sps, &mut header)?;
		}

		if nalu.header.ref_idc != 0 {
			Parser::parse_dec_ref_pic_marking(&mut r, &nalu, &mut header)?;
		}

		if pps.entropy_coding_mode_flag && !header.slice_type.is_i() && !header.slice_type.is_si() {
			header.cabac_init_idc = r.read_ue_max(2)?;
		}

		// 7.4.3: SliceQPY lies in -QpBdOffsetY..=51.
		let pic_init_qp = 26 + i32::from(pps.pic_init_qp_minus26);
		let qp_bd_offset_y = 6 * i32::from(sps.bit_depth_luma_minus8);
		header.slice_qp_delta = r.read_se_bounded(-qp_bd_offset_y - pic_init_qp, 51 - pic_init_qp)?;

		if header.slice_type.is_sp() || header.slice_type.is_si() {
			if header.slice_type.is_sp() {
				header.sp_for_switch_flag = r.read_bit()?;
			}

			// 7.4.3: QSY lies in 0..=51.
			let pic_init_qs = 26 + i32::from(pps.pic_init_qs_minus26);
			header.slice_qs_delta = r.read_se_bounded(-pic_init_qs, 51 - pic_init_qs)?;
		}

		if pps.deblocking_filter_control_present_flag {
			header.disable_deblocking_filter_idc = r.read_ue_max(2)?;

			if header.disable_deblocking_filter_idc != 1 {
				header.slice_alpha_c0_offset_div2 = r.read_se_bounded(-6, 6)?;
				header.slice_beta_offset_div2 = r.read_se_bounded(-6, 6)?;
			}
		}

		let epb = r.num_epb();
		// The bits read, header byte included and emulation prevention bytes excluded.
		header.header_bit_size = (nalu.as_ref().len() - epb) * 8 - r.num_bits_left();

		header.n_emulation_prevention_bytes = epb;

		// 7.3.4: slice data follows the header, holding at least one macroblock.
		if !r.has_more_rbsp_data() {
			return Err(Error::Invalid("slice header without slice data"));
		}

		Ok(Slice { header, nalu })
	}

	/// The SPS last parsed with `sps_id`.
	pub fn get_sps(&self, sps_id: u8) -> Option<&Arc<Sps>> {
		self.active_spses.get(&sps_id)
	}

	/// The PPS last parsed with `pps_id`, against the SPS its id named then. A slice naming it
	/// through [`Parser::parse_slice_header`] brings it up to date with a changed SPS.
	pub fn get_pps(&self, pps_id: u8) -> Option<&Arc<Pps>> {
		self.active_ppses.get(&pps_id).map(|(_, pps)| pps)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Writes `sps` as a NAL unit and parses it back.
	fn round_trip(sps: &Sps) -> Result<Sps> {
		let mut bytes = Vec::new();
		sps.write(3, &mut bytes)?;
		Sps::parse(&bytes[4..])
	}

	/// 7-19 to 7-22: the builder's luma crop survives a round trip at the crop unit the
	/// bitstream signals, whatever order the setters ran in.
	#[test]
	fn frame_crop_uses_the_signalled_chroma_format() {
		let visible = |sps: &Sps| {
			let parsed = round_trip(sps).expect("the SPS parses");
			assert_eq!(parsed.visible_rectangle(), sps.visible_rectangle());
			parsed.visible_rectangle().max
		};

		// 7-19 and 7-20: monochrome High crops in single luma samples.
		let mono = SpsBuilder::new()
			.profile_idc(Profile::High)
			.resolution(100, 66)
			.chroma_format_idc(0)
			.frame_mbs_only_flag(true)
			.build();
		assert_eq!((mono.frame_crop_right_offset, mono.frame_crop_bottom_offset), (12, 14));
		assert_eq!(visible(&mono), Point { x: 100, y: 66 });

		// Main doesn't code chroma_format_idc, so a decoder infers 4:2:0's pairs even
		// though the builder left it at 0.
		let main = SpsBuilder::new()
			.profile_idc(Profile::Main)
			.frame_mbs_only_flag(true)
			.resolution(1920, 1080)
			.build();
		assert_eq!(main.frame_crop_bottom_offset, 4);
		assert_eq!(visible(&main), Point { x: 1920, y: 1080 });
	}

	/// A failed write appends nothing, rather than leaving half a NAL unit.
	#[test]
	fn a_failed_write_appends_nothing() {
		let sps = SpsBuilder::new().chroma_format_idc(1).frame_mbs_only_flag(true).build();
		let mut pps = (*PpsBuilder::new(sps).build()).clone();
		pps.num_slice_groups_minus1 = 1;

		let mut out = vec![0xaa];
		assert!(pps.write(3, &mut out).is_err());
		assert_eq!(out, [0xaa]);
	}

	/// 7.4.2.1.1.1: a scaling list delta outside its range fails the SPS.
	#[test]
	fn a_scaling_delta_out_of_range_fails() {
		let parse = |code| {
			let mut list = [0u8; 1];
			let bits = crate::bits::exp_golomb(code);
			Parser::parse_scaling_list(&mut BitReader::new(&bits), &mut list, &mut false).map(|()| list[0])
		};
		// Deltas of 127 and -128 from the initial 8.
		assert_eq!(parse(253), Ok(135));
		assert_eq!(parse(256), Ok(136));
		// i32::MAX, which once overflowed the sum.
		assert!(parse(u32::MAX - 2).is_err());
		// 128 and -129.
		assert!(parse(255).is_err());
		assert!(parse(258).is_err());
	}

	/// Scaling lists whose steps span more than 127 survive a round trip, the
	/// synthesizer writing each delta modulo 256 within the parser's bound.
	#[test]
	fn wide_scaling_lists_round_trip() {
		let mut sps = Sps {
			profile_idc: 100,
			chroma_format_idc: 1,
			frame_mbs_only_flag: true,
			seq_scaling_matrix_present_flag: true,
			..Default::default()
		};
		let alternating: [u8; 16] = std::array::from_fn(|i| if i % 2 == 0 { 255 } else { 1 });
		// A repeated tail of 255, and steps of 254 both ways.
		sps.scaling_lists_4x4[0] = [255; 16];
		sps.scaling_lists_4x4[1] = alternating;
		let parsed = round_trip(&sps).expect("the SPS parses");
		assert_eq!(parsed.scaling_lists_4x4[0], [255; 16]);
		assert_eq!(parsed.scaling_lists_4x4[1], alternating);
	}

	/// 7.4.1.2.1: a PPS names its SPS by id, so a slice after a changed SPS rebinds the PPS, or
	/// drops it when the PPS no longer parses against it.
	#[test]
	fn a_changed_sps_rebinds_its_pps() {
		let nal = |write: &dyn Fn(&mut Vec<u8>) -> Result<()>| {
			let mut bytes = Vec::new();
			write(&mut bytes).unwrap();
			Nalu::new(&bytes[4..]).unwrap().into_owned()
		};
		let sps = |log2_max_frame_num_minus4, bit_depth_luma_minus8| Sps {
			profile_idc: 110,
			chroma_format_idc: 1,
			frame_mbs_only_flag: true,
			log2_max_frame_num_minus4,
			bit_depth_luma_minus8,
			..Default::default()
		};
		let deep = sps(0, 2);
		// Below 8-bit's floor of -26, within 10-bit's of -38.
		let pps = PpsBuilder::new(Arc::new(sps(0, 2))).pic_init_qp_minus26(-30).build();

		let mut parser = Parser::default();
		parser.parse_sps(&nal(&|out| deep.write(3, out))).unwrap();
		parser.parse_pps(&nal(&|out| pps.write(3, out))).unwrap();

		// An IDR slice header coded against the changed SPS, then a byte of stand-in slice data.
		let idr = |sps: Sps| {
			let pps = PpsBuilder::new(Arc::new(sps)).pic_init_qp_minus26(-30).build();
			let header = SliceHeaderBuilder::new(&pps).slice_type(SliceType::I).build();
			let mut bytes = Vec::new();
			let nal = crate::NaluHeader {
				ref_idc: 3,
				type_: NaluType::SliceIdr,
			};
			header.write(nal, &pps, &mut bytes).unwrap();
			bytes.push(0xff);
			Nalu::new(&bytes[4..]).unwrap().into_owned()
		};

		// The PPS follows the changed SPS once a slice names it.
		parser.parse_sps(&nal(&|out| sps(4, 2).write(3, out))).unwrap();
		assert_eq!(parser.get_pps(0).unwrap().sps.log2_max_frame_num_minus4, 0);
		parser.parse_slice_header(idr(sps(4, 2))).unwrap();
		assert_eq!(parser.get_pps(0).unwrap().sps.log2_max_frame_num_minus4, 4);

		// One that no longer parses against it is dropped.
		parser.parse_sps(&nal(&|out| sps(4, 0).write(3, out))).unwrap();
		assert!(parser.parse_slice_header(idr(sps(4, 2))).is_err());
		assert!(parser.get_pps(0).is_none());
	}

	/// 7.4.3.1: a list modifies at most `num_ref_idx_lX_active_minus1 + 1` entries.
	#[test]
	fn ref_pic_list_modifications_are_bounded() {
		let mut out = Vec::new();
		let mut w = crate::bits::NalWriter::new(&mut out, 0, 1);
		for _ in 0..2 {
			w.write_ue(0u32).unwrap();
			w.write_ue(0u32).unwrap();
		}
		w.write_ue(3u32).unwrap();
		w.flush();
		let parse = |minus1| {
			let mut list = Vec::new();
			Parser::parse_ref_pic_list_modification(&mut BitReader::ebsp(&out[5..]), minus1, &mut list)
				.map(|()| list.len())
		};
		assert_eq!(parse(1), Ok(2));
		assert!(parse(0).is_err());
	}

	/// 7.4.2.1.1: the visible rectangle runs from the left and top crop to the right and bottom.
	#[test]
	fn the_visible_rectangle_spans_the_crop() {
		let sps = Sps {
			profile_idc: 66,
			chroma_format_idc: 1,
			frame_mbs_only_flag: true,
			pic_width_in_mbs_minus1: 3,
			pic_height_in_map_units_minus1: 3,
			frame_cropping_flag: true,
			frame_crop_left_offset: 8,
			frame_crop_bottom_offset: 4,
			..Default::default()
		};
		let rect = sps.visible_rectangle();
		assert_eq!((rect.min.x, rect.min.y, rect.max.x, rect.max.y), (16, 0, 64, 56));
		let parsed = round_trip(&sps).unwrap().visible_rectangle();
		assert_eq!((parsed.max.x - parsed.min.x, parsed.max.y - parsed.min.y), (48, 56));
	}

	/// A.3.1 item a: a frame holds at most its level's MaxFS macroblocks, Level 1b's
	/// included (Level 1.1 with `constraint_set3_flag` in Baseline).
	#[test]
	fn a_frame_fits_its_level() {
		let parse = |level_idc, constraint_set3_flag, width_mbs: u16, height_mbs: u16| {
			let sps = Sps {
				profile_idc: 66,
				constraint_set3_flag,
				level_idc,
				chroma_format_idc: 1,
				frame_mbs_only_flag: true,
				pic_width_in_mbs_minus1: width_mbs - 1,
				pic_height_in_map_units_minus1: height_mbs - 1,
				..Default::default()
			};
			round_trip(&sps).map(|_| ())
		};
		// Level 1's MaxFS of 99, which Level 1b shares.
		assert_eq!(parse(10, false, 11, 9), Ok(()));
		assert!(parse(10, false, 11, 10).is_err());
		assert!(parse(11, true, 11, 10).is_err());
		// Level 1.1's 396, without the flag.
		assert_eq!(parse(11, false, 22, 18), Ok(()));
		assert!(parse(11, false, 22, 19).is_err());
	}

	/// E.2.1: `max_num_ref_frames <= max_dec_frame_buffering <= MaxDpbFrames`, and
	/// `max_num_reorder_frames <= max_dec_frame_buffering`; HRD parameters round-trip beside them.
	#[test]
	fn the_vui_bounds_its_dpb() {
		let parse = |max_num_ref_frames, max_dec_frame_buffering, max_num_reorder_frames| {
			let mut hrd = Hrd {
				cpb_cnt_minus1: 1,
				bit_rate_scale: 2,
				cpb_size_scale: 3,
				initial_cpb_removal_delay_length_minus1: 23,
				cpb_removal_delay_length_minus1: 23,
				dpb_output_delay_length_minus1: 23,
				time_offset_length: 24,
				..Default::default()
			};
			hrd.bit_rate_value_minus1[..2].copy_from_slice(&[1_000, 2_000]);
			hrd.cpb_size_value_minus1[..2].copy_from_slice(&[3_000, 4_000]);
			hrd.cbr_flag[1] = true;
			let sps = Sps {
				profile_idc: 66,
				// Level 1: a 99-macroblock frame leaves room for 396 / 99 = 4 in the DPB.
				level_idc: 10,
				chroma_format_idc: 1,
				frame_mbs_only_flag: true,
				pic_width_in_mbs_minus1: 10,
				pic_height_in_map_units_minus1: 8,
				max_num_ref_frames,
				vui_parameters_present_flag: true,
				vui_parameters: Vui {
					nal_hrd_parameters_present_flag: true,
					nal_hrd_parameters: hrd.clone(),
					low_delay_hrd_flag: true,
					bitstream_restriction_flag: true,
					max_dec_frame_buffering,
					max_num_reorder_frames,
					..Default::default()
				},
				..Default::default()
			};
			let parsed = round_trip(&sps)?;
			assert_eq!(parsed.vui_parameters.nal_hrd_parameters, hrd);
			assert!(parsed.vui_parameters.low_delay_hrd_flag);
			Ok::<_, Error>((
				parsed.vui_parameters.max_dec_frame_buffering,
				parsed.vui_parameters.max_num_reorder_frames,
			))
		};
		assert_eq!(parse(2, 4, 4), Ok((4, 4)));
		assert_eq!(parse(2, 2, 0), Ok((2, 0)));
		assert!(parse(2, 5, 0).is_err(), "more than MaxDpbFrames");
		assert!(parse(3, 2, 0).is_err(), "fewer than max_num_ref_frames");
		assert!(parse(2, 3, 4).is_err(), "reorders more than it buffers");
	}

	/// 7.3.4: slice data, at least one macroblock, follows the slice header.
	#[test]
	fn a_slice_header_needs_slice_data() {
		let sps = Arc::new(Sps {
			profile_idc: 66,
			chroma_format_idc: 1,
			frame_mbs_only_flag: true,
			..Default::default()
		});
		let pps = PpsBuilder::new(Arc::clone(&sps)).build();
		let header = SliceHeaderBuilder::new(&pps).slice_type(SliceType::I).build();
		let nal = crate::NaluHeader {
			ref_idc: 3,
			type_: NaluType::SliceIdr,
		};
		let mut parser = Parser::default();
		let mut bytes = Vec::new();
		sps.write(3, &mut bytes).unwrap();
		parser.parse_sps(&Nalu::new(&bytes[4..]).unwrap()).unwrap();
		bytes.clear();
		pps.write(3, &mut bytes).unwrap();
		parser.parse_pps(&Nalu::new(&bytes[4..]).unwrap()).unwrap();

		enum Tail {
			Nothing,
			StopBit,
			Data,
		}
		// The header, then nothing, rbsp_slice_trailing_bits alone, or a byte of stand-in slice data.
		let slice = |tail| {
			let mut bytes = Vec::new();
			let padding = header.write(nal, &pps, &mut bytes).unwrap();
			match (tail, padding) {
				(Tail::Nothing, _) => {}
				(Tail::StopBit, 0) => bytes.push(0x80),
				(Tail::StopBit, _) => *bytes.last_mut().unwrap() |= 1 << (padding - 1),
				(Tail::Data, _) => bytes.push(0xff),
			}
			Nalu::new(&bytes[4..]).unwrap().into_owned()
		};
		for tail in [Tail::Nothing, Tail::StopBit] {
			assert_eq!(
				parser.parse_slice_header(slice(tail)).err(),
				Some(Error::Invalid("slice header without slice data"))
			);
		}
		assert!(parser.parse_slice_header(slice(Tail::Data)).is_ok());
	}

	/// (7-12): the cycle's sum is kept whole, whatever range its prefixes or it
	/// reach, since only the order counts derived from it must fit an `i32`, and
	/// a cycle may hold the full 255 offsets.
	#[test]
	fn the_cycle_sum_is_kept_whole() {
		let cycle = |offsets: &[i32]| {
			let mut sps = Sps {
				profile_idc: 66,
				chroma_format_idc: 1,
				frame_mbs_only_flag: true,
				pic_order_cnt_type: 1,
				num_ref_frames_in_pic_order_cnt_cycle: offsets.len() as u8,
				..Default::default()
			};
			sps.offset_for_ref_frame[..offsets.len()].copy_from_slice(offsets);
			round_trip(&sps).map(|sps| sps.expected_delta_per_pic_order_cnt_cycle)
		};
		let half = 1 << 30;
		assert_eq!(cycle(&[half, half, -half, -half]), Ok(0));
		assert_eq!(cycle(&[half, half]), Ok(1 << 31));
		assert_eq!(cycle(&[i32::MIN + 1; 255]), Ok(255 * i64::from(i32::MIN + 1)));
	}
}
