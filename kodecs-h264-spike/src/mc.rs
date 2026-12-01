//! Luma motion compensation (8.4.2.2.1): the call site Verus proves meets the kernels' memory
//! contract for every motion vector, including ones pointing far outside the picture.

pub mod kernels;

use vstd::prelude::*;

verus! {

/// Samples of padding around a [`Plane`], replicating its edges: blocks whose filter footprint
/// stays inside it read the plane directly, and the rest go through edge emulation.
pub const PAD: usize = 32;

/// The widest picture any level allows, in samples: 16 * 1055 (see `Sps::lemma_dpb_bounded`).
pub const MAX_DIM: usize = 16880;

/// A set of kernels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kernels {
    /// The scalar twins.
    Scalar,
    /// `core::arch` AVX2 intrinsics.
    Intrinsics,
    /// Hand-written AVX2 assembly.
    Asm,
}

/// Kernels this CPU runs, checked when made: the only way to pick SIMD ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Isa {
    kernels: Kernels,
}

/// Which samples a kernel computes (Table 8-12's G, b, h, and j).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// The integer samples G.
    Copy,
    /// The horizontal half samples b.
    H,
    /// The vertical half samples h.
    V,
    /// The center half samples j.
    Hv,
}

/// The memory contract every kernel relies on: with `origin` the top-left of the filter's
/// footprint (two rows above and two columns left of the block), the `h + 5` rows of `w + 5`
/// samples from it are inside `src`, and the `h` rows of `w` from `dst` inside `dst`.
pub open spec fn contract(dst_len: nat, dst_stride: nat, src_len: nat, origin: nat, src_stride: nat, w: nat, h: nat) -> bool {
    &&& w == 4 || w == 8 || w == 16
    &&& 1 <= h <= 16
    &&& dst_stride >= w
    &&& origin + (h + 4) * src_stride + w + 5 <= src_len
    &&& (h - 1) * dst_stride + w <= dst_len
}

/// Runs one kernel over a block: the only call into the `unsafe` kernels, whose memory
/// contract its precondition states.
#[verifier::external_body]
pub fn filter(
    isa: Isa,
    kind: Filter,
    dst: &mut [u8],
    dst_stride: usize,
    src: &[u8],
    origin: usize,
    src_stride: usize,
    w: usize,
    h: usize,
)
    requires
        contract(old(dst).len() as nat, dst_stride as nat, src.len() as nat, origin as nat, src_stride as nat, w as nat, h as nat),
    ensures
        final(dst).len() == old(dst).len(),
{
    kernels_dispatch(isa, kind, dst, dst_stride, src, origin, src_stride, w, h)
}

/// A reference picture's luma plane, padded by [`PAD`] samples of its replicated edges.
pub struct Plane {
    /// The samples, `stride` per row, `height + 2 * PAD` rows.
    pub data: Vec<u8>,
    /// The picture's width in samples.
    pub width: usize,
    /// The picture's height in samples.
    pub height: usize,
    /// `width + 2 * PAD`.
    pub stride: usize,
}

impl Plane {
    /// The layout every [`Plane`] keeps.
    pub open spec fn wf(&self) -> bool {
        &&& 1 <= self.width <= MAX_DIM
        &&& 1 <= self.height <= MAX_DIM
        &&& self.stride == self.width + 2 * PAD
        &&& self.data.len() == self.stride * (self.height + 2 * PAD)
    }

    /// Pads a `width` by `height` picture.
    pub fn new(samples: &[u8], width: usize, height: usize) -> (p: Plane)
        requires
            1 <= width <= MAX_DIM,
            1 <= height <= MAX_DIM,
            samples.len() == width * height,
        ensures
            p.wf(),
    {
        let stride = width + 2 * PAD;
        let rows = height + 2 * PAD;
        proof {
            assert(stride * rows <= (MAX_DIM + 2 * PAD) * (MAX_DIM + 2 * PAD)) by (nonlinear_arith)
                requires
                    stride <= MAX_DIM + 2 * PAD,
                    rows <= MAX_DIM + 2 * PAD,
            ;
        }
        let mut data: Vec<u8> = Vec::with_capacity(stride * rows);
        let mut row: usize = 0;
        while row < rows
            invariant
                1 <= width <= MAX_DIM,
                1 <= height <= MAX_DIM,
                samples.len() == width * height,
                stride == width + 2 * PAD,
                rows == height + 2 * PAD,
                row <= rows,
                data.len() == row * stride,
            decreases rows - row,
        {
            let sy = clamp(row, PAD, height);
            let mut col: usize = 0;
            while col < stride
                invariant
                    1 <= width <= MAX_DIM,
                    1 <= height <= MAX_DIM,
                    samples.len() == width * height,
                    stride == width + 2 * PAD,
                    rows == height + 2 * PAD,
                    row < rows,
                    sy < height,
                    col <= stride,
                    data.len() == row * stride + col,
                decreases stride - col,
            {
                let sx = clamp(col, PAD, width);
                proof {
                    assert(sy * width + sx < width * height) by (nonlinear_arith)
                        requires
                            sy < height,
                            sx < width,
                    ;
                    assert(row * stride + col + 1 <= (MAX_DIM + 2 * PAD) * (MAX_DIM + 2 * PAD))
                        by (nonlinear_arith)
                        requires
                            row < rows,
                            col < stride,
                            stride <= MAX_DIM + 2 * PAD,
                            rows <= MAX_DIM + 2 * PAD,
                    ;
                }
                data.push(samples[sy * width + sx]);
                col += 1;
            }
            proof {
                assert((row + 1) * stride == row * stride + stride) by (nonlinear_arith);
            }
            row += 1;
        }
        proof {
            assert(rows * stride == stride * rows) by (nonlinear_arith);
        }
        Plane { data, width, height, stride }
    }
}

/// `Clip3(0, len - 1, i - pad)`: a padded index's sample in an unpadded row or column.
fn clamp(i: usize, pad: usize, len: usize) -> (r: usize)
    requires
        len >= 1,
    ensures
        r < len,
{
    if i < pad {
        0
    } else if i - pad >= len {
        len - 1
    } else {
        i - pad
    }
}

/// The footprint every prediction reads, one wider and taller than a kernel's for the quarter
/// samples that average with a neighbor's half sample: `(w + 6)` by `(h + 6)`, at most 22.
const SCRATCH_STRIDE: usize = 22;

/// Predicts a `w` by `h` luma block at (`x`, `y`) in the current picture, displaced by the
/// quarter-sample motion vector (`mvx`, `mvy`), into `dst` with rows `dst_stride` apart.
pub fn predict(
    isa: Isa,
    dst: &mut [u8],
    dst_stride: usize,
    plane: &Plane,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    mvx: i32,
    mvy: i32,
)
    requires
        plane.wf(),
        w == 4 || w == 8 || w == 16,
        h == 4 || h == 8 || h == 16,
        x <= MAX_DIM,
        y <= MAX_DIM,
        dst_stride >= w,
        (h - 1) * dst_stride + w <= old(dst).len(),
    ensures
        final(dst).len() == old(dst).len(),
{
    let (dx, fx) = split(mvx);
    let (dy, fy) = split(mvy);
    // The footprint's top-left, two samples above and left of the block.
    let x0 = x as i64 + dx - 2;
    let y0 = y as i64 + dy - 2;
    let steps = plan(fx, fy);
    let pad = PAD as i64;
    if x0 >= -pad && y0 >= -pad && x0 + w as i64 + 6 <= plane.width as i64 + pad && y0 + h as i64 + 6
        <= plane.height as i64 + pad {
        let ox = (x0 + pad) as usize;
        let oy = (y0 + pad) as usize;
        proof {
            assert(oy * plane.stride + ox + (h + 5) * plane.stride + w + 6 <= plane.data.len())
                by (nonlinear_arith)
                requires
                    ox + w + 6 <= plane.stride,
                    oy + h + 6 <= plane.height + 2 * PAD,
                    plane.data.len() == plane.stride * (plane.height + 2 * PAD),
            ;
        }
        apply(isa, dst, dst_stride, plane.data.as_slice(), oy * plane.stride + ox, plane.stride, w, h, steps);
    } else {
        let mut scratch: Vec<u8> = Vec::new();
        emulate(&mut scratch, plane, x0, y0, w + 6, h + 6);
        proof {
            assert((h + 5) * SCRATCH_STRIDE + w + 6 <= scratch.len()) by (nonlinear_arith)
                requires
                    h <= 16,
                    w <= 16,
                    scratch.len() == SCRATCH_STRIDE * SCRATCH_STRIDE,
            ;
        }
        apply(isa, dst, dst_stride, scratch.as_slice(), 0, SCRATCH_STRIDE, w, h, steps);
    }
}

/// Splits a quarter-sample vector component into its integer part, floored, and its fraction.
fn split(v: i32) -> (r: (i64, u8))
    ensures
        -0x2000_0000 <= r.0 < 0x2000_0000,
        r.1 < 4,
{
    // Shifted to be non-negative, where division floors.
    let biased = v as i64 + 0x8000_0000;
    (biased / 4 - 0x2000_0000, (biased % 4) as u8)
}

/// One kernel's output: which, from the footprint shifted by (`dx`, `dy`).
type Step = (Filter, usize, usize);

/// The kernels a fractional position needs: one, or two whose outputs average (8-10 to 8-21,
/// Table 8-12).
fn plan(fx: u8, fy: u8) -> (r: (Step, Option<Step>))
    requires
        fx < 4,
        fy < 4,
    ensures
        r.0.1 <= 1 && r.0.2 <= 1,
        r.1 matches Some(s) ==> s.1 <= 1 && s.2 <= 1,
{
    match (fx, fy) {
        (0, 0) => ((Filter::Copy, 0, 0), None),
        (2, 0) => ((Filter::H, 0, 0), None),
        (0, 2) => ((Filter::V, 0, 0), None),
        (2, 2) => ((Filter::Hv, 0, 0), None),
        (1, 0) => ((Filter::Copy, 0, 0), Some((Filter::H, 0, 0))),
        (3, 0) => ((Filter::Copy, 1, 0), Some((Filter::H, 0, 0))),
        (0, 1) => ((Filter::Copy, 0, 0), Some((Filter::V, 0, 0))),
        (0, 3) => ((Filter::Copy, 0, 1), Some((Filter::V, 0, 0))),
        (2, 1) => ((Filter::H, 0, 0), Some((Filter::Hv, 0, 0))),
        (2, 3) => ((Filter::H, 0, 1), Some((Filter::Hv, 0, 0))),
        (1, 2) => ((Filter::V, 0, 0), Some((Filter::Hv, 0, 0))),
        (3, 2) => ((Filter::V, 1, 0), Some((Filter::Hv, 0, 0))),
        (1, 1) => ((Filter::H, 0, 0), Some((Filter::V, 0, 0))),
        (3, 1) => ((Filter::H, 0, 0), Some((Filter::V, 1, 0))),
        (1, 3) => ((Filter::H, 0, 1), Some((Filter::V, 0, 0))),
        _ => ((Filter::H, 0, 1), Some((Filter::V, 1, 0))),
    }
}

/// Runs a plan's kernels over the `(w + 6)` by `(h + 6)` footprint at `origin` in `src`.
fn apply(
    isa: Isa,
    dst: &mut [u8],
    dst_stride: usize,
    src: &[u8],
    origin: usize,
    stride: usize,
    w: usize,
    h: usize,
    steps: (Step, Option<Step>),
)
    requires
        w == 4 || w == 8 || w == 16,
        h == 4 || h == 8 || h == 16,
        dst_stride >= w,
        (h - 1) * dst_stride + w <= old(dst).len(),
        origin + (h + 5) * stride + w + 6 <= src.len(),
        steps.0.1 <= 1 && steps.0.2 <= 1,
        steps.1 matches Some(s) ==> s.1 <= 1 && s.2 <= 1,
    ensures
        final(dst).len() == old(dst).len(),
{
    let ((kind, dx, dy), second) = steps;
    proof {
        assert(origin + dy * stride + dx + (h + 4) * stride + w + 5 <= src.len()) by (nonlinear_arith)
            requires
                dx <= 1,
                dy <= 1,
                origin + (h + 5) * stride + w + 6 <= src.len(),
        ;
    }
    match second {
        None => filter(isa, kind, dst, dst_stride, src, origin + dy * stride + dx, stride, w, h),
        Some((kind2, dx2, dy2)) => {
            let mut a = [0u8; 256];
            let mut b = [0u8; 256];
            proof {
                assert((h - 1) * 16 + w <= 256) by (nonlinear_arith)
                    requires
                        h <= 16,
                        w <= 16,
                ;
                assert(origin + dy2 * stride + dx2 + (h + 4) * stride + w + 5 <= src.len())
                    by (nonlinear_arith)
                    requires
                        dx2 <= 1,
                        dy2 <= 1,
                        origin + (h + 5) * stride + w + 6 <= src.len(),
                ;
            }
            filter(isa, kind, &mut a, 16, src, origin + dy * stride + dx, stride, w, h);
            filter(isa, kind2, &mut b, 16, src, origin + dy2 * stride + dx2, stride, w, h);
            blend(isa, dst, dst_stride, &a, &b, w, h);
        },
    }
}

/// Copies the `w` by `h` footprint at (`x0`, `y0`), which may lie anywhere, into `scratch`
/// with [`SCRATCH_STRIDE`], clamping each coordinate into the picture as 8-228 and 8-229 do.
fn emulate(scratch: &mut Vec<u8>, plane: &Plane, x0: i64, y0: i64, w: usize, h: usize)
    requires
        plane.wf(),
        -0x4000_0000 <= x0 <= 0x4000_0000,
        -0x4000_0000 <= y0 <= 0x4000_0000,
        w <= SCRATCH_STRIDE,
        h <= SCRATCH_STRIDE,
    ensures
        final(scratch).len() == SCRATCH_STRIDE * SCRATCH_STRIDE,
{
    scratch.clear();
    scratch.resize(SCRATCH_STRIDE * SCRATCH_STRIDE, 0);
    let mut r: usize = 0;
    while r < h
        invariant
            plane.wf(),
            -0x4000_0000 <= x0 <= 0x4000_0000,
            -0x4000_0000 <= y0 <= 0x4000_0000,
            w <= SCRATCH_STRIDE,
            h <= SCRATCH_STRIDE,
            r <= h,
            scratch.len() == SCRATCH_STRIDE * SCRATCH_STRIDE,
        decreases h - r,
    {
        let sy = clamp_i64(y0 + r as i64, plane.height);
        let mut c: usize = 0;
        while c < w
            invariant
                plane.wf(),
                -0x4000_0000 <= x0 <= 0x4000_0000,
                w <= SCRATCH_STRIDE,
                h <= SCRATCH_STRIDE,
                r < h,
                c <= w,
                sy < plane.height,
                scratch.len() == SCRATCH_STRIDE * SCRATCH_STRIDE,
            decreases w - c,
        {
            let sx = clamp_i64(x0 + c as i64, plane.width);
            proof {
                assert((sy + PAD) * plane.stride + sx + PAD < plane.data.len()) by (nonlinear_arith)
                    requires
                        sy < plane.height,
                        sx < plane.width,
                        plane.stride == plane.width + 2 * PAD,
                        plane.data.len() == plane.stride * (plane.height + 2 * PAD),
                ;
                assert(r * SCRATCH_STRIDE + c < SCRATCH_STRIDE * SCRATCH_STRIDE) by (nonlinear_arith)
                    requires
                        r < SCRATCH_STRIDE,
                        c < SCRATCH_STRIDE,
                ;
            }
            scratch.set(r * SCRATCH_STRIDE + c, plane.data[(sy + PAD) * plane.stride + sx + PAD]);
            c += 1;
        }
        r += 1;
    }
}

/// `Clip3(0, len - 1, i)`.
fn clamp_i64(i: i64, len: usize) -> (r: usize)
    requires
        1 <= len <= MAX_DIM,
    ensures
        r < len,
{
    if i < 0 {
        0
    } else if i >= len as i64 {
        len - 1
    } else {
        i as usize
    }
}

/// `dst = (a + b + 1) >> 1` over a block, with `a` and `b` 16 apart: [`average`], or its SIMD
/// twin for 16-wide blocks.
#[verifier::external_body]
fn blend(isa: Isa, dst: &mut [u8], dst_stride: usize, a: &[u8], b: &[u8], w: usize, h: usize)
    requires
        1 <= h <= 16,
        w <= 16,
        dst_stride >= w,
        (h - 1) * dst_stride + w <= old(dst).len(),
        a.len() == 256,
        b.len() == 256,
    ensures
        final(dst).len() == old(dst).len(),
{
    blend_dispatch(isa, dst, dst_stride, a, b, w, h)
}

/// `dst = (a + b + 1) >> 1` over a block, with `a` and `b` 16 apart.
fn average(dst: &mut [u8], dst_stride: usize, a: &[u8], b: &[u8], w: usize, h: usize)
    requires
        1 <= h <= 16,
        w <= 16,
        dst_stride >= w,
        (h - 1) * dst_stride + w <= old(dst).len(),
        a.len() == 256,
        b.len() == 256,
    ensures
        final(dst).len() == old(dst).len(),
{
    let mut y: usize = 0;
    while y < h
        invariant
            1 <= h <= 16,
            w <= 16,
            dst_stride >= w,
            (h - 1) * dst_stride + w <= dst.len(),
            dst.len() == old(dst).len(),
            a.len() == 256,
            b.len() == 256,
            y <= h,
        decreases h - y,
    {
        let mut x: usize = 0;
        while x < w
            invariant
                1 <= h <= 16,
                w <= 16,
                dst_stride >= w,
                (h - 1) * dst_stride + w <= dst.len(),
                dst.len() == old(dst).len(),
                a.len() == 256,
                b.len() == 256,
                y < h,
                x <= w,
            decreases w - x,
        {
            proof {
                assert(y * dst_stride + x < dst.len()) by (nonlinear_arith)
                    requires
                        y < h,
                        x < w,
                        (h - 1) * dst_stride + w <= dst.len(),
                ;
                assert(y * 16 + x < 256) by (nonlinear_arith)
                    requires
                        y < 16,
                        x < 16,
                ;
            }
            let i = y * 16 + x;
            dst[y * dst_stride + x] = ((a[i] as u16 + b[i] as u16 + 1) >> 1) as u8;
            x += 1;
        }
        y += 1;
    }
}

} // verus!

impl Isa {
	/// `kernels`, when this CPU runs them.
	pub fn new(kernels: Kernels) -> Option<Self> {
		let supported = match kernels {
			Kernels::Scalar => true,
			#[cfg(target_arch = "x86_64")]
			Kernels::Intrinsics => std::is_x86_feature_detected!("avx2"),
			#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
			Kernels::Asm => std::is_x86_feature_detected!("avx2"),
			#[allow(unreachable_patterns, reason = "every set is reachable on Linux x86-64")]
			_ => false,
		};
		supported.then_some(Self { kernels })
	}

	/// The fastest kernels this CPU runs: one choice at startup, never a fallback per call.
	pub fn detect() -> Self {
		[Kernels::Asm, Kernels::Intrinsics]
			.into_iter()
			.find_map(Self::new)
			.unwrap_or(Self { kernels: Kernels::Scalar })
	}

	/// Which kernels these are.
	pub fn kernels(self) -> Kernels {
		self.kernels
	}
}

/// [`blend`]'s body, outside Verus: it trusts the contract the call site proved.
fn blend_dispatch(isa: Isa, dst: &mut [u8], dst_stride: usize, a: &[u8], b: &[u8], w: usize, h: usize) {
	#[cfg(target_arch = "x86_64")]
	if w == 16 && isa.kernels != Kernels::Scalar {
		debug_assert!((h - 1) * dst_stride + w <= dst.len());
		// SAFETY: `blend`'s precondition covers `h` rows of 16 in `dst`, `a`, and `b`, and
		// `Isa::new` admits SIMD kernels only with AVX2.
		unsafe { kernels::intrinsics::avg16(dst.as_mut_ptr(), dst_stride, a.as_ptr(), b.as_ptr(), h) };
		return;
	}
	average(dst, dst_stride, a, b, w, h);
}

/// [`filter`]'s body, outside Verus: it trusts the contract the call site proved.
#[allow(clippy::too_many_arguments, reason = "the kernels' contract, spelled out")]
fn kernels_dispatch(
	isa: Isa,
	kind: Filter,
	dst: &mut [u8],
	dst_stride: usize,
	src: &[u8],
	origin: usize,
	src_stride: usize,
	w: usize,
	h: usize,
) {
	// The block's G, two rows and two columns into the footprint.
	let g = origin + 2 * src_stride + 2;
	#[cfg(target_arch = "x86_64")]
	if w == 16 && kind != Filter::Copy && isa.kernels != Kernels::Scalar {
		debug_assert!(origin + (h + 4) * src_stride + w + 5 <= src.len());
		debug_assert!((h - 1) * dst_stride + w <= dst.len());
		let (d, s) = (dst.as_mut_ptr(), src[g..].as_ptr());
		#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
		if isa.kernels == Kernels::Asm {
			// SAFETY: `filter`'s precondition is the kernels' memory contract, and `Isa::new`
			// admits `Asm` only with AVX2.
			unsafe {
				match kind {
					Filter::H => kernels::asm::h16(d, dst_stride, s, src_stride, h),
					Filter::V => kernels::asm::v16(d, dst_stride, s, src_stride, h),
					_ => kernels::asm::hv16(d, dst_stride, s, src_stride, h),
				}
			}
			return;
		}
		// SAFETY: as above, for `Intrinsics`.
		unsafe {
			match kind {
				Filter::H => kernels::intrinsics::h16(d, dst_stride, s, src_stride, h),
				Filter::V => kernels::intrinsics::v16(d, dst_stride, s, src_stride, h),
				_ => kernels::intrinsics::hv16(d, dst_stride, s, src_stride, h),
			}
		}
		return;
	}
	let f = match kind {
		Filter::Copy => kernels::scalar::copy,
		Filter::H => kernels::scalar::h,
		Filter::V => kernels::scalar::v,
		Filter::Hv => kernels::scalar::hv,
	};
	f(dst, dst_stride, src, g, src_stride, w, h);
}

#[cfg(test)]
mod tests;
