pub const CELT_SIG_SCALE: f32 = 32768.0f32;

#[inline]
pub fn FLOAT2INT16(x: f32) -> i16 {
	let x = x * CELT_SIG_SCALE;
	let x = x.max(-32768.0);
	let x = x.min(32767.0);
	float2int(x) as i16
}
/// libopus's `float2int`, which is `lrintf` (or SSE's `cvtss2si`) on every platform it
/// builds for: round to nearest, ties to even.
#[inline]
pub fn float2int(x: f32) -> i32 {
	x.round_ties_even() as i32
}
