//! Safe bindings for the kernel's Video4Linux 2 (v4l2) API, forked from the
//! `v4l` crate with the `videodev2.h` bindings checked in, so a build needs
//! neither libclang nor the kernel headers. Only the `v4l2` backend survived
//! the fork: every call is an ioctl on the device node, nothing links libv4l.
//!
//! # Overview
//!
//! Video devices on Linux can be accessed by path or by index (which then corresponds to a path),
//! e.g. "/dev/video0" for the device which first became known to the system.
//!
//! There are three methods of dealing with (capture) device memory:
//! * `MMAP` (memory region in device memory or kernel space, mapped into userspace)
//! * `User` pointer (memory region allocated in host memory, written into by the kernel)
//! * `DMA` (direct memory access for memory transfer without involving the CPU)
//!
//! The following schematic shows the `mmap` and `userptr` mechanisms:
//!
//! **mmap**
//!
//! 1. `device --[MAP]--> kernel --[MAP]--> user`
//! 2. `device --[DMA]--> kernel --[MAP]--> user`
//!
//! **userptr**
//!
//! 3. `device --[DMA]-->                   user`
//!
//!
//! It is important to note that user pointer is for device-to-user memory transfer whereas
//! DMA is for device-to-device transfer, e.g. directly uploading a captured frame into GPU
//! memory.
//!
//! As you can see, user pointer and DMA are potential candidates for zero-copy applications where
//! buffers should be writable. If a read-only buffer is good enough, MMAP buffers are fine and
//! do not incur any copy overhead either. Most (if not all) devices reporting streaming I/O
//! capabilities support MMAP buffer sharing, but not all support user pointer access.
//!
//! The regular user of this crate will mainly be interested in frame capturing.
//! Here is a very brief example of streaming I/O with memory mapped buffers:
//!
//! ```no_run
//! use kodecs_v4l::buffer::Type;
//! use kodecs_v4l::io::traits::CaptureStream;
//! use kodecs_v4l::prelude::*;
//!
//! let mut dev = Device::new(0).expect("Failed to open device");
//!
//! let mut stream =
//!     MmapStream::with_buffers(&mut dev, Type::VideoCapture, 4).expect("Failed to create buffer stream");
//!
//! loop {
//!     let (buf, meta) = stream.next().unwrap();
//!     println!(
//!         "Buffer size: {}, seq: {}, timestamp: {}",
//!        buf.len(),
//!        meta.sequence,
//!        meta.timestamp
//!    );
//!}
//!```
//!

// Every call is a Linux ioctl, so elsewhere the crate is an empty stub, and a
// dependent only needs it on Linux.
#![cfg(target_os = "linux")]

pub mod sys;

pub mod v4l2;

pub mod buffer;
pub mod capability;
pub mod context;
pub mod device;
pub mod format;
pub mod fraction;
pub mod frameinterval;
pub mod framesize;
pub mod memory;
pub mod parameters;
pub mod timestamp;
pub mod video;

pub mod io;

pub use {
	capability::Capabilities,
	device::Device,
	format::{Format, FourCC},
	fraction::Fraction,
	frameinterval::FrameInterval,
	framesize::FrameSize,
	memory::Memory,
	timestamp::Timestamp,
};

/// A driver's NUL-terminated string field, which may fill the whole array and
/// isn't guaranteed to be UTF-8.
fn c_string(bytes: &[u8]) -> String {
	let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
	String::from_utf8_lossy(&bytes[..len]).into_owned()
}

pub mod prelude {
	pub use crate::device::Device;
	pub use crate::io::{mmap::Stream as MmapStream, userptr::Stream as UserptrStream};
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn driver_strings_never_panic() {
		assert_eq!(c_string(b"vivid\0\0\0"), "vivid");
		assert_eq!(c_string(b"full"), "full");
		assert_eq!(c_string(b"stale\0junk"), "stale");
		assert_eq!(c_string(b"bad\xff\0"), "bad\u{fffd}");
	}

	#[test]
	fn kernel_flags_survive_conversion() {
		// A newer kernel can return any bit, alone or alongside known flags.
		for raw in (0..32).flat_map(|bit| [1u32 << bit, !(1u32 << bit)]) {
			assert_eq!(u32::from(buffer::Flags::from(raw)), raw);
			assert_eq!(u32::from(capability::Flags::from(raw)), raw);
			assert_eq!(u32::from(format::Flags::from(raw)), raw);
			assert_eq!(u32::from(format::description::Flags::from(raw)), raw);
			assert_eq!(u32::from(parameters::Capabilities::from(raw)), raw);
			assert_eq!(u32::from(video::capture::parameters::Modes::from(raw)), raw);
		}
	}
}
