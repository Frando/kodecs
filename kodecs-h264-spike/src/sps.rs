//! The sequence parameter set (7.3.2.1.1), its VUI (E.1.1) and HRD (E.1.2), and the level
//! limits (Table A-1) that bound what it implies.

use vstd::prelude::*;

use crate::bits::{Error, Reader};
use crate::scaling::{self, Matrix};

verus! {

/// The largest `MaxFS`, in macroblocks, of any level (6 to 6.2).
pub const MAX_FS: u32 = 139264;
/// The largest `MaxDpbMbs` of any level (6 to 6.2).
pub const MAX_DPB_MBS: u32 = 696320;

/// What a level allows (Table A-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// `MaxFS`: the most macroblocks in a frame.
    pub max_fs: u32,
    /// `MaxDpbMbs`: the most macroblocks the decoded picture buffer holds.
    pub max_dpb_mbs: u32,
}

impl Limits {
    /// Every level's limits are within the largest level's.
    pub open spec fn wf(&self) -> bool {
        0 < self.max_fs <= MAX_FS && self.max_fs <= self.max_dpb_mbs <= MAX_DPB_MBS
    }

    /// The limits of `level_idc`, which for 11 depends on the profile (level 1b, A.3.1).
    pub fn new(profile_idc: u8, constraint_set3: bool, level_idc: u8) -> (r: Result<Limits, Error>)
        ensures
            r matches Ok(l) ==> l.wf(),
    {
        let (max_fs, max_dpb_mbs) = match level_idc {
            9 | 10 => (99, 396),
            11 => {
                if constraint_set3 && (profile_idc == 66 || profile_idc == 77 || profile_idc == 88) {
                    (99, 396)
                } else {
                    (396, 900)
                }
            },
            12 | 13 | 20 => (396, 2376),
            21 => (792, 4752),
            22 | 30 => (1620, 8100),
            31 => (3600, 18000),
            32 => (5120, 20480),
            40 | 41 => (8192, 32768),
            42 => (8704, 34816),
            50 => (22080, 110400),
            51 | 52 => (36864, 184320),
            60..=62 => (139264, 696320),
            _ => return Err(Error::Range),
        };
        Ok(Limits { max_fs, max_dpb_mbs })
    }
}

/// How picture order counts are coded (8.2.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PicOrderCnt {
    /// Type 0: an LSB in every slice header.
    Lsb {
        /// `log2_max_pic_order_cnt_lsb_minus4 + 4`, in 4..=16.
        log2_max_lsb: u8,
    },
    /// Type 1: deltas from a cycle of expected offsets.
    Cycle {
        /// `delta_pic_order_always_zero_flag`.
        delta_always_zero: bool,
        /// `offset_for_non_ref_pic`.
        offset_for_non_ref_pic: i32,
        /// `offset_for_top_to_bottom_field`.
        offset_for_top_to_bottom_field: i32,
        /// `offset_for_ref_frame`, at most 255 of them.
        offset_for_ref_frame: Vec<i32>,
    },
    /// Type 2: output order is decoding order.
    Decode,
}

/// One coded picture buffer's HRD parameters (E.1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cpb {
    /// `bit_rate_value_minus1`.
    pub bit_rate_value_minus1: u32,
    /// `cpb_size_value_minus1`.
    pub cpb_size_value_minus1: u32,
    /// `cbr_flag`.
    pub cbr: bool,
}

/// Hypothetical reference decoder parameters (E.1.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hrd {
    /// `bit_rate_scale`.
    pub bit_rate_scale: u8,
    /// `cpb_size_scale`.
    pub cpb_size_scale: u8,
    /// One per CPB, `cpb_cnt_minus1 + 1` of them: 1 to 32.
    pub cpbs: Vec<Cpb>,
    /// `initial_cpb_removal_delay_length_minus1`.
    pub initial_cpb_removal_delay_length_minus1: u8,
    /// `cpb_removal_delay_length_minus1`.
    pub cpb_removal_delay_length_minus1: u8,
    /// `dpb_output_delay_length_minus1`.
    pub dpb_output_delay_length_minus1: u8,
    /// `time_offset_length`.
    pub time_offset_length: u8,
}

impl Hrd {
    /// The CPB count is within 1..=32.
    pub open spec fn wf(&self) -> bool {
        1 <= self.cpbs.len() <= 32
    }

    fn parse(r: &mut Reader) -> (res: Result<Hrd, Error>)
        requires
            old(r).wf(),
        ensures
            final(r).wf(),
            res matches Ok(h) ==> h.wf(),
    {
        let count = r.ue_max(31)? + 1;
        let bit_rate_scale = r.bits(4)? as u8;
        let cpb_size_scale = r.bits(4)? as u8;
        let mut cpbs: Vec<Cpb> = Vec::new();
        let mut i: u32 = 0;
        while i < count
            invariant
                r.wf(),
                count <= 32,
                i <= count,
                cpbs.len() == i,
            decreases count - i,
        {
            let bit_rate_value_minus1 = r.ue()?;
            let cpb_size_value_minus1 = r.ue()?;
            let cbr = r.flag()?;
            cpbs.push(Cpb { bit_rate_value_minus1, cpb_size_value_minus1, cbr });
            i += 1;
        }
        Ok(Hrd {
            bit_rate_scale,
            cpb_size_scale,
            cpbs,
            initial_cpb_removal_delay_length_minus1: r.bits(5)? as u8,
            cpb_removal_delay_length_minus1: r.bits(5)? as u8,
            dpb_output_delay_length_minus1: r.bits(5)? as u8,
            time_offset_length: r.bits(5)? as u8,
        })
    }
}

/// `video_signal_type` (E.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoSignal {
    /// `video_format`.
    pub video_format: u8,
    /// `video_full_range_flag`.
    pub full_range: bool,
    /// The colour description, when present.
    pub colour: Option<Colour>,
}

/// `colour_description` (E.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    /// `colour_primaries`.
    pub primaries: u8,
    /// `transfer_characteristics`.
    pub transfer: u8,
    /// `matrix_coefficients`.
    pub matrix: u8,
}

/// `aspect_ratio_info` (E.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AspectRatio {
    /// `aspect_ratio_idc`.
    pub idc: u8,
    /// `sar_width`, when `idc` is 255 (`Extended_SAR`), else 0.
    pub sar_width: u16,
    /// `sar_height`, when `idc` is 255, else 0.
    pub sar_height: u16,
}

/// `timing_info` (E.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// `num_units_in_tick`, never zero.
    pub num_units_in_tick: u32,
    /// `time_scale`, never zero.
    pub time_scale: u32,
    /// `fixed_frame_rate_flag`.
    pub fixed_frame_rate: bool,
}

/// `bitstream_restriction` (E.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restriction {
    /// `motion_vectors_over_pic_boundaries_flag`.
    pub motion_vectors_over_pic_boundaries: bool,
    /// `max_bytes_per_pic_denom`, up to 16.
    pub max_bytes_per_pic_denom: u8,
    /// `max_bits_per_mb_denom`, up to 16.
    pub max_bits_per_mb_denom: u8,
    /// `log2_max_mv_length_horizontal`, up to 16.
    pub log2_max_mv_length_horizontal: u8,
    /// `log2_max_mv_length_vertical`, up to 16.
    pub log2_max_mv_length_vertical: u8,
    /// `max_num_reorder_frames`, up to `max_dec_frame_buffering`.
    pub max_num_reorder_frames: u8,
    /// `max_dec_frame_buffering`, from `max_num_ref_frames` to `MaxDpbFrames`.
    pub max_dec_frame_buffering: u8,
}

/// Video usability information (E.1.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vui {
    /// `aspect_ratio_info`, when present.
    pub aspect_ratio: Option<AspectRatio>,
    /// `overscan_appropriate_flag`.
    pub overscan_appropriate: Option<bool>,
    /// `video_signal_type`.
    pub video_signal: Option<VideoSignal>,
    /// `chroma_sample_loc_type_top_field` and `_bottom_field`, each up to 5.
    pub chroma_loc: Option<[u8; 2]>,
    /// `timing_info`.
    pub timing: Option<Timing>,
    /// `nal_hrd_parameters`.
    pub nal_hrd: Option<Hrd>,
    /// `vcl_hrd_parameters`.
    pub vcl_hrd: Option<Hrd>,
    /// `low_delay_hrd_flag`, false without either HRD.
    pub low_delay_hrd: bool,
    /// `pic_struct_present_flag`.
    pub pic_struct_present: bool,
    /// `bitstream_restriction`.
    pub restriction: Option<Restriction>,
}

impl Vui {
    /// Each HRD is well formed.
    pub open spec fn wf(&self) -> bool {
        &&& self.nal_hrd matches Some(h) ==> h.wf()
        &&& self.vcl_hrd matches Some(h) ==> h.wf()
    }

    fn parse(r: &mut Reader) -> (res: Result<Vui, Error>)
        requires
            old(r).wf(),
        ensures
            final(r).wf(),
            res matches Ok(v) ==> v.wf(),
    {
        let aspect_ratio = if r.flag()? {
            let idc = r.bits(8)? as u8;
            if idc == 255 {
                let sar_width = r.bits(16)? as u16;
                Some(AspectRatio { idc, sar_width, sar_height: r.bits(16)? as u16 })
            } else {
                Some(AspectRatio { idc, sar_width: 0, sar_height: 0 })
            }
        } else {
            None
        };
        let overscan_appropriate = if r.flag()? {
            Some(r.flag()?)
        } else {
            None
        };
        let video_signal = if r.flag()? {
            let video_format = r.bits(3)? as u8;
            let full_range = r.flag()?;
            let colour = if r.flag()? {
                let primaries = r.bits(8)? as u8;
                let transfer = r.bits(8)? as u8;
                Some(Colour { primaries, transfer, matrix: r.bits(8)? as u8 })
            } else {
                None
            };
            Some(VideoSignal { video_format, full_range, colour })
        } else {
            None
        };
        let chroma_loc = if r.flag()? {
            let top = r.ue_max(5)? as u8;
            Some([top, r.ue_max(5)? as u8])
        } else {
            None
        };
        let timing = if r.flag()? {
            let num_units_in_tick = r.bits(32)?;
            let time_scale = r.bits(32)?;
            if num_units_in_tick == 0 || time_scale == 0 {
                return Err(Error::Range);
            }
            Some(Timing { num_units_in_tick, time_scale, fixed_frame_rate: r.flag()? })
        } else {
            None
        };
        let nal_hrd = if r.flag()? {
            Some(Hrd::parse(r)?)
        } else {
            None
        };
        let vcl_hrd = if r.flag()? {
            Some(Hrd::parse(r)?)
        } else {
            None
        };
        let low_delay_hrd = if nal_hrd.is_some() || vcl_hrd.is_some() {
            r.flag()?
        } else {
            false
        };
        let pic_struct_present = r.flag()?;
        let restriction = if r.flag()? {
            let motion_vectors_over_pic_boundaries = r.flag()?;
            let max_bytes_per_pic_denom = r.ue_max(16)? as u8;
            let max_bits_per_mb_denom = r.ue_max(16)? as u8;
            let log2_max_mv_length_horizontal = r.ue_max(16)? as u8;
            let log2_max_mv_length_vertical = r.ue_max(16)? as u8;
            // Checked against the DPB size by the caller, which knows it.
            let max_num_reorder_frames = r.ue_max(16)? as u8;
            let max_dec_frame_buffering = r.ue_max(16)? as u8;
            Some(Restriction {
                motion_vectors_over_pic_boundaries,
                max_bytes_per_pic_denom,
                max_bits_per_mb_denom,
                log2_max_mv_length_horizontal,
                log2_max_mv_length_vertical,
                max_num_reorder_frames,
                max_dec_frame_buffering,
            })
        } else {
            None
        };
        Ok(Vui {
            aspect_ratio,
            overscan_appropriate,
            video_signal,
            chroma_loc,
            timing,
            nal_hrd,
            vcl_hrd,
            low_delay_hrd,
            pic_struct_present,
            restriction,
        })
    }
}

/// `frame_cropping`, in luma samples (7.4.2.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crop {
    /// Columns cropped from the left.
    pub left: u32,
    /// Columns cropped from the right.
    pub right: u32,
    /// Rows cropped from the top.
    pub top: u32,
    /// Rows cropped from the bottom.
    pub bottom: u32,
}

/// A sequence parameter set, restricted to progressive 8-bit 4:2:0 (7.3.2.1.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sps {
    /// `profile_idc`.
    pub profile_idc: u8,
    /// `constraint_set0_flag` to `constraint_set5_flag` in bits 7 to 2, and `reserved_zero_2bits`.
    pub constraint_flags: u8,
    /// `level_idc`.
    pub level_idc: u8,
    /// The level's limits.
    pub limits: Limits,
    /// `seq_parameter_set_id`, up to 31.
    pub id: u8,
    /// The scaling lists, after fall-back rule A (Table 7-2); flat when absent.
    pub scaling: Option<Matrix>,
    /// `log2_max_frame_num_minus4 + 4`, in 4..=16.
    pub log2_max_frame_num: u8,
    /// `pic_order_cnt_type` and what it brings.
    pub pic_order_cnt: PicOrderCnt,
    /// `max_num_ref_frames`, up to `MaxDpbFrames`.
    pub max_num_ref_frames: u8,
    /// `gaps_in_frame_num_value_allowed_flag`.
    pub gaps_in_frame_num_allowed: bool,
    /// `PicWidthInMbs`.
    pub width_mbs: u32,
    /// `FrameHeightInMbs`.
    pub height_mbs: u32,
    /// `direct_8x8_inference_flag`.
    pub direct_8x8_inference: bool,
    /// `frame_cropping`, when present.
    pub crop: Option<Crop>,
    /// `vui_parameters`, when present.
    pub vui: Option<Vui>,
    /// `MaxDpbFrames` (A.3.1): how many frames the decoded picture buffer holds.
    pub max_dpb_frames: u8,
}

impl Sps {
    /// What the parser guarantees: every size the SPS implies is within its level.
    pub open spec fn wf(&self) -> bool {
        let fs = self.width_mbs * self.height_mbs;
        &&& self.limits.wf()
        &&& self.id <= 31
        &&& 4 <= self.log2_max_frame_num <= 16
        &&& self.pic_order_cnt matches PicOrderCnt::Lsb { log2_max_lsb } ==> 4 <= log2_max_lsb <= 16
        &&& self.pic_order_cnt matches PicOrderCnt::Cycle { offset_for_ref_frame, .. }
            ==> offset_for_ref_frame.len() <= 255
        &&& 1 <= self.width_mbs && 1 <= self.height_mbs
        &&& fs <= self.limits.max_fs
        &&& self.width_mbs * self.width_mbs <= 8 * self.limits.max_fs
        &&& self.height_mbs * self.height_mbs <= 8 * self.limits.max_fs
        &&& 1 <= self.max_dpb_frames <= 16
        &&& self.max_dpb_frames * fs <= self.limits.max_dpb_mbs
        &&& self.max_num_ref_frames <= self.max_dpb_frames
        &&& self.scaling matches Some(m) ==> m.wf()
        &&& self.vui matches Some(v) ==> v.wf()
        &&& self.vui matches Some(v) ==> (v.restriction matches Some(b) ==> {
            &&& self.max_num_ref_frames <= b.max_dec_frame_buffering <= self.max_dpb_frames
            &&& b.max_num_reorder_frames <= b.max_dec_frame_buffering
        })
    }

    /// `PicSizeInMbs` for a frame.
    pub open spec fn frame_mbs(&self) -> int {
        self.width_mbs * self.height_mbs
    }

    /// The decoded picture buffer, in macroblocks, never exceeds the largest level's.
    pub proof fn lemma_dpb_bounded(&self)
        requires
            self.wf(),
        ensures
            self.max_dpb_frames * self.frame_mbs() <= MAX_DPB_MBS,
            self.frame_mbs() <= MAX_FS,
            self.width_mbs <= 1055,
            self.height_mbs <= 1055,
    {
        assert(self.width_mbs <= 1055) by (nonlinear_arith)
            requires
                self.width_mbs * self.width_mbs <= 8 * MAX_FS,
        ;
        assert(self.height_mbs <= 1055) by (nonlinear_arith)
            requires
                self.height_mbs * self.height_mbs <= 8 * MAX_FS,
        ;
    }

    /// Parses an SPS RBSP, refusing one outside the decoder's scope or over its level's limits.
    pub fn parse(rbsp: &[u8]) -> (res: Result<Sps, Error>)
        ensures
            res matches Ok(sps) ==> sps.wf(),
    {
        let mut reader = Reader::new(rbsp, false)?;
        let r = &mut reader;
        let profile_idc = r.bits(8)? as u8;
        let constraint_flags = r.bits(8)? as u8;
        let level_idc = r.bits(8)? as u8;
        let limits = Limits::new(profile_idc, constraint_flags & 0x10 != 0, level_idc)?;
        let id = r.ue_max(31)? as u8;

        let mut scaling = None;
        if profile_idc == 100 || profile_idc == 110 || profile_idc == 122 || profile_idc == 244
            || profile_idc == 44 || profile_idc == 83 || profile_idc == 86 || profile_idc == 118
            || profile_idc == 128 || profile_idc == 138 || profile_idc == 139 || profile_idc == 134
            || profile_idc == 135
        {
            let chroma_format_idc = r.ue_max(3)?;
            if chroma_format_idc != 1 {
                return Err(Error::Unsupported);
            }
            let bit_depth_luma_minus8 = r.ue_max(6)?;
            let bit_depth_chroma_minus8 = r.ue_max(6)?;
            if bit_depth_luma_minus8 != 0 || bit_depth_chroma_minus8 != 0 {
                return Err(Error::Unsupported);
            }
            // qpprime_y_zero_transform_bypass_flag: only High 4:4:4 Predictive may set it.
            if r.flag()? {
                return Err(Error::Unsupported);
            }
            if r.flag()? {
                scaling = Some(scaling::parse(r, 8, None)?);
            }
        }

        let log2_max_frame_num = (r.ue_max(12)? + 4) as u8;
        let pic_order_cnt = match r.ue_max(2)? {
            0 => PicOrderCnt::Lsb { log2_max_lsb: (r.ue_max(12)? + 4) as u8 },
            1 => {
                let delta_always_zero = r.flag()?;
                let offset_for_non_ref_pic = r.se()?;
                let offset_for_top_to_bottom_field = r.se()?;
                let count = r.ue_max(255)?;
                let mut offset_for_ref_frame: Vec<i32> = Vec::new();
                let mut i: u32 = 0;
                while i < count
                    invariant
                        r.wf(),
                        count <= 255,
                        i <= count,
                        offset_for_ref_frame.len() == i,
                    decreases count - i,
                {
                    offset_for_ref_frame.push(r.se()?);
                    i += 1;
                }
                PicOrderCnt::Cycle {
                    delta_always_zero,
                    offset_for_non_ref_pic,
                    offset_for_top_to_bottom_field,
                    offset_for_ref_frame,
                }
            },
            _ => PicOrderCnt::Decode,
        };

        let max_num_ref_frames = r.ue()?;
        let gaps_in_frame_num_allowed = r.flag()?;
        // Wider than any level allows: PicWidthInMbs * PicWidthInMbs <= 8 * MaxFS (A.3.1).
        let width_mbs = r.ue_max(1054)? + 1;
        let height_mbs = r.ue_max(1054)? + 1;
        if !r.flag()? {
            // frame_mbs_only_flag: interlaced coding is out of scope.
            return Err(Error::Unsupported);
        }
        let direct_8x8_inference = r.flag()?;

        proof {
            assert(width_mbs * height_mbs <= 1055 * 1055 && width_mbs * width_mbs <= 1055 * 1055
                && height_mbs * height_mbs <= 1055 * 1055 && width_mbs * height_mbs >= 1)
                by (nonlinear_arith)
                requires
                    1 <= width_mbs <= 1055,
                    1 <= height_mbs <= 1055,
            ;
        }
        let fs = width_mbs * height_mbs;
        if fs > limits.max_fs || width_mbs * width_mbs > 8 * limits.max_fs || height_mbs * height_mbs > 8
            * limits.max_fs {
            return Err(Error::Level);
        }
        // MaxDpbFrames = Min(MaxDpbMbs / (PicWidthInMbs * FrameHeightInMbs), 16) (A.3.1).
        let by_level = limits.max_dpb_mbs / fs;
        let max_dpb_frames = if by_level < 16 { by_level } else { 16 };
        proof {
            assert(max_dpb_frames * fs <= limits.max_dpb_mbs) by (nonlinear_arith)
                requires
                    fs > 0,
                    by_level == limits.max_dpb_mbs / fs,
                    max_dpb_frames <= by_level,
            ;
            assert(by_level >= 1) by (nonlinear_arith)
                requires
                    fs > 0,
                    fs <= limits.max_fs,
                    limits.max_fs <= limits.max_dpb_mbs,
                    by_level == limits.max_dpb_mbs / fs,
            ;
        }
        if max_num_ref_frames > max_dpb_frames {
            return Err(Error::Level);
        }

        let crop = if r.flag()? {
            let left = r.ue()?;
            let right = r.ue()?;
            let top = r.ue()?;
            let bottom = r.ue()?;
            // CropUnitX and CropUnitY are both 2 for progressive 4:2:0: the crop leaves a
            // picture at least one chroma sample in each direction.
            if 2 * (left as u64 + right as u64) >= 16 * width_mbs as u64 || 2 * (top as u64
                + bottom as u64) >= 16 * height_mbs as u64 {
                return Err(Error::Range);
            }
            Some(Crop { left: 2 * left, right: 2 * right, top: 2 * top, bottom: 2 * bottom })
        } else {
            None
        };

        let vui = if r.flag()? {
            let vui = Vui::parse(r)?;
            match vui.restriction {
                Some(b) if (b.max_dec_frame_buffering as u32) < max_num_ref_frames
                    || b.max_dec_frame_buffering as u32 > max_dpb_frames || b.max_num_reorder_frames
                    > b.max_dec_frame_buffering => {
                    return Err(Error::Level);
                },
                _ => {},
            }
            Some(vui)
        } else {
            None
        };

        if r.more_data() {
            return Err(Error::Range);
        }

        Ok(Sps {
            profile_idc,
            constraint_flags,
            level_idc,
            limits,
            id,
            scaling,
            log2_max_frame_num,
            pic_order_cnt,
            max_num_ref_frames: max_num_ref_frames as u8,
            gaps_in_frame_num_allowed,
            width_mbs,
            height_mbs,
            direct_8x8_inference,
            crop,
            vui,
            max_dpb_frames: max_dpb_frames as u8,
        })
    }
}

} // verus!
