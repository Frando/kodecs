use std::path::PathBuf;

/// Why decoding, fetching, or checking a stream failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
	/// The bitstream failed to parse where the harness splits it into access units.
	#[error("bitstream: {0}")]
	Bitstream(#[from] kodecs_h264::Error),

	/// OpenH264 returned a nonzero `DECODING_STATE`, a mask of its `dsXxx` flags.
	#[error("OpenH264 decoding state {0:#x}")]
	OpenH264(i32),

	/// FFmpeg returned an error.
	#[error("FFmpeg: {0}")]
	Ffmpeg(#[from] ffmpeg_next::Error),

	/// A decoder output a picture outside the scope it was given, such as 4:2:2 or 10-bit.
	#[error("unsupported picture: {0}")]
	Unsupported(String),

	/// Reading or writing a file failed.
	#[error("{path}: {source}")]
	Io {
		/// The file.
		path: PathBuf,
		/// What failed.
		source: std::io::Error,
	},

	/// A conformance archive failed to read.
	#[error("{path}: {source}")]
	Zip {
		/// The archive.
		path: PathBuf,
		/// What failed.
		source: zip::result::ZipError,
	},

	/// Downloading a conformance archive failed.
	#[error("fetching {url}: {reason}")]
	Fetch {
		/// What was fetched.
		url: String,
		/// Why it failed.
		reason: String,
	},

	/// A conformance archive's sha256 is not the one the manifest pins.
	#[error("{path} has sha256 {actual}, expected {expected}")]
	Checksum {
		/// The archive.
		path: PathBuf,
		/// The pinned sha256.
		expected: &'static str,
		/// The archive's.
		actual: String,
	},

	/// A decoded picture differs from the reference output.
	#[error("picture {picture} differs from the reference: {detail}")]
	Mismatch {
		/// The picture's index in output order.
		picture: usize,
		/// Where it differs.
		detail: String,
	},

	/// The decoder output a different number of pictures than the reference holds.
	#[error("decoded {decoded} pictures, the reference holds {expected}")]
	Count {
		/// Pictures the decoder output.
		decoded: usize,
		/// Pictures the reference holds.
		expected: usize,
	},
}

/// A [`Result`](std::result::Result) whose error is [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
