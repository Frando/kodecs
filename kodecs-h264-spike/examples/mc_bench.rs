//! Times luma motion compensation's kernels per set (scalar, intrinsics, assembly), the cost of
//! the safe call around them, and whole predictions over random vectors.
//!
//! `cargo run --release --example mc_bench -p kodecs-h264-spike`; pin it to one core
//! (`taskset -c 2`) for steadier numbers.

use std::hint::black_box;
use std::time::Instant;

use kodecs_h264_spike::mc::{Filter, Isa, Kernels, Plane, filter, predict};

/// The fastest of several runs of `iters` calls, in nanoseconds per call.
fn time(iters: u32, mut f: impl FnMut(u32)) -> f64 {
	(0..7)
		.map(|_| {
			let start = Instant::now();
			for i in 0..iters {
				f(i);
			}
			start.elapsed().as_nanos() as f64 / f64::from(iters)
		})
		.fold(f64::INFINITY, f64::min)
}

fn main() {
	let isas: Vec<Isa> = [Kernels::Scalar, Kernels::Intrinsics, Kernels::Asm]
		.into_iter()
		.filter_map(Isa::new)
		.collect();
	let (width, height) = (1920, 1088);
	let mut seed = 0x1234_5678_9abc_def0u64;
	let mut next = move || {
		seed ^= seed << 13;
		seed ^= seed >> 7;
		seed ^= seed << 17;
		seed
	};
	let samples: Vec<u8> = (0..width * height).map(|_| next() as u8).collect();
	let plane = Plane::new(&samples, width, height);
	let stride = plane.stride;
	let mut dst = vec![0u8; 256];

	println!("16x16 kernels through `filter`, ns per block:");
	println!("{:<12} {:>8} {:>8} {:>8}", "", "H", "V", "HV");
	// Footprints inside the plane, spread over it so the cache sees a real working set.
	let origins: Vec<usize> = (0..4096)
		.map(|_| {
			let x = (next() % (width as u64 - 32)) as usize + 32;
			let y = (next() % (height as u64 - 32)) as usize + 32;
			y * stride + x
		})
		.collect();
	for &isa in &isas {
		let mut row = Vec::new();
		for kind in [Filter::H, Filter::V, Filter::Hv] {
			row.push(time(1 << 20, |i| {
				let origin = origins[i as usize & 4095];
				filter(
					isa,
					kind,
					black_box(&mut dst),
					16,
					black_box(&plane.data),
					origin,
					stride,
					16,
					16,
				);
			}));
		}
		println!(
			"{:<12} {:>8.1} {:>8.1} {:>8.1}",
			format!("{:?}", isa.kernels()),
			row[0],
			row[1],
			row[2]
		);
	}

	#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
	if isas.iter().any(|isa| isa.kernels() == Kernels::Asm) {
		use kodecs_h264_spike::mc::kernels::{asm, intrinsics};
		println!("\nThe call around the kernel, HV 16x16, ns per block:");
		let data = plane.data.as_ptr();
		let out = dst.as_mut_ptr();
		let direct = time(1 << 20, |i| {
			// SAFETY: each origin's footprint is inside the plane, and the CPU has AVX2.
			unsafe {
				asm::hv16(
					black_box(out),
					16,
					data.add(origins[i as usize & 4095] + 2 * stride + 2),
					stride,
					16,
				)
			}
		});
		let direct_intrinsics = time(1 << 20, |i| {
			// SAFETY: as above.
			unsafe {
				intrinsics::hv16(
					black_box(out),
					16,
					data.add(origins[i as usize & 4095] + 2 * stride + 2),
					stride,
					16,
				)
			}
		});
		let asm_isa = Isa::new(Kernels::Asm).unwrap();
		let wrapped = time(1 << 20, |i| {
			filter(
				asm_isa,
				Filter::Hv,
				black_box(&mut dst),
				16,
				black_box(&plane.data),
				origins[i as usize & 4095],
				stride,
				16,
				16,
			);
		});
		println!("asm, called directly:        {direct:.1}");
		println!("intrinsics, called directly: {direct_intrinsics:.1}");
		println!("asm, through `filter`:       {wrapped:.1}");
	}

	println!("\n`predict`, 16x16 at random positions and vectors, ns per block:");
	let blocks: Vec<(usize, usize, i32, i32)> = (0..4096)
		.map(|_| {
			let x = (next() % (width as u64 / 16)) as usize * 16;
			let y = (next() % (height as u64 / 16)) as usize * 16;
			// Mostly small vectors, as real streams have, some reaching past the edge.
			let mv = |r: u64| (r % 513) as i32 - 256;
			(x, y, mv(next()), mv(next()))
		})
		.collect();
	for &isa in &isas {
		let ns = time(1 << 18, |i| {
			let (x, y, mvx, mvy) = blocks[i as usize & 4095];
			predict(isa, black_box(&mut dst), 16, &plane, x, y, 16, 16, mvx, mvy);
		});
		println!("{:<12} {ns:>8.1}", format!("{:?}", isa.kernels()));
	}
}
