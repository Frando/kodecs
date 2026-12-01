//! The ITU-T H.264.1 conformance streams in kodecs-h264's scope, and checking a decoder's output
//! against their reference output bit for bit.
//!
//! The archives are fetched from the ITU by URL and pinned by sha256 in `conformance.txt`
//! rather than committed. They are kept in `$KODECS_H264_CONFORMANCE`, else
//! `$XDG_CACHE_HOME/kodecs-h264/conformance`, else `~/.cache/kodecs-h264/conformance`; one
//! missing there is downloaded with `curl`, and one whose sha256 differs fails.

use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::{AccessUnits, Decoder, Error, Result, access_units};

/// Where the ITU publishes the archives.
const BASE: &str = "https://www.itu.int/wftp3/av-arch/jvt-site/draft_conformance";

/// One conformance stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stream {
	/// The archive's path on the ITU's conformance site, such as `AVCv1/BA1_Sony_D.zip`.
	pub path: &'static str,
	/// The archive's sha256, in hex.
	pub sha256: &'static str,
	/// The bitstream's name in the archive.
	pub bitstream: &'static str,
	/// The reference output's name in the archive: every picture, in output order, as I420.
	pub reference: &'static str,
}

impl Stream {
	/// The stream's name, its archive's without the extension, such as `BA1_Sony_D`.
	pub fn name(&self) -> &'static str {
		let file = self.path.rsplit('/').next().unwrap_or(self.path);
		file.strip_suffix(".zip").unwrap_or(file)
	}

	/// The archive's URL.
	pub fn url(&self) -> String {
		format!("{BASE}/{}", self.path)
	}
}

/// Every conformance stream in scope: progressive, 8-bit, 4:2:0, up to High profile.
pub fn streams() -> Vec<Stream> {
	include_str!("../conformance.txt")
		.lines()
		.filter(|line| !line.is_empty() && !line.starts_with('#'))
		.map(|line| {
			let mut fields = line.split_whitespace();
			let mut next = || fields.next().expect("conformance.txt lines have four fields");
			Stream {
				path: next(),
				sha256: next(),
				bitstream: next(),
				reference: next(),
			}
		})
		.collect()
}

/// The stream named `name`.
pub fn stream(name: &str) -> Option<Stream> {
	streams().into_iter().find(|stream| stream.name() == name)
}

/// The directory the archives are kept in.
pub fn dir() -> PathBuf {
	if let Some(dir) = std::env::var_os("KODECS_H264_CONFORMANCE") {
		return dir.into();
	}
	let cache = std::env::var_os("XDG_CACHE_HOME")
		.map(PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".cache")))
		.expect("HOME or XDG_CACHE_HOME is set");
	cache.join("kodecs-h264/conformance")
}

/// A fetched and verified conformance archive.
#[derive(Debug, Clone)]
pub struct Archive {
	/// The stream it holds.
	pub stream: Stream,
	/// Where it is kept.
	pub path: PathBuf,
}

impl Archive {
	/// Fetches `stream`'s archive unless it is already kept, then checks its sha256.
	pub fn fetch(stream: Stream) -> Result<Self> {
		let dir = dir();
		let path = dir.join(stream.path.rsplit('/').next().unwrap_or(stream.path));
		if !path.exists() {
			download(&stream.url(), &dir, &path)?;
		}

		let mut file = File::open(&path).map_err(|source| io(&path, source))?;
		let mut hasher = Sha256::new();
		let mut buf = vec![0; 1 << 20];
		loop {
			match file.read(&mut buf).map_err(|source| io(&path, source))? {
				0 => break,
				n => hasher.update(&buf[..n]),
			}
		}
		let actual = hex(&hasher.finalize());
		if actual != stream.sha256 {
			return Err(Error::Checksum {
				path,
				expected: stream.sha256,
				actual,
			});
		}
		Ok(Self { stream, path })
	}

	/// The bitstream.
	pub fn bitstream(&self) -> Result<Vec<u8>> {
		let mut bytes = Vec::new();
		self.open(self.stream.bitstream, |entry| entry.read_to_end(&mut bytes).map(drop))?;
		Ok(bytes)
	}

	/// Decodes the bitstream with `decoder`, failing on the first picture that differs from the
	/// reference output, and returns how many pictures matched.
	pub fn check(&self, decoder: &mut dyn Decoder) -> Result<usize> {
		let stream = self.bitstream()?;
		let units = access_units(&stream, true)?;
		self.open(self.stream.reference, |reference| {
			Ok(compare(&stream, &units, decoder, &mut BufReader::new(reference)))
		})?
	}

	fn open<T>(
		&self,
		name: &str,
		read: impl FnOnce(&mut zip::read::ZipFile<'_, File>) -> std::io::Result<T>,
	) -> Result<T> {
		let zip = |source| Error::Zip {
			path: self.path.clone(),
			source,
		};
		let file = File::open(&self.path).map_err(|source| io(&self.path, source))?;
		let mut archive = zip::ZipArchive::new(file).map_err(zip)?;
		let mut entry = archive.by_name(name).map_err(zip)?;
		read(&mut entry).map_err(|source| io(&self.path.join(name), source))
	}
}

/// Decodes every access unit and compares each picture, in output order, with the next one the
/// reference holds.
fn compare(stream: &[u8], units: &AccessUnits, decoder: &mut dyn Decoder, reference: &mut impl Read) -> Result<usize> {
	let mut pictures = 0;
	let mut expected = Vec::new();
	let mut next = |decoder: &mut dyn Decoder, pictures: &mut usize| -> Result<bool> {
		let Some(picture) = decoder.receive()? else {
			return Ok(false);
		};
		expected.resize(picture.i420_len(), 0);
		let read = read_full(reference, &mut expected).map_err(|source| io(Path::new("reference"), source))?;
		if read < expected.len() {
			return Err(Error::Count {
				decoded: *pictures + 1,
				expected: *pictures,
			});
		}

		let mut at = 0;
		for index in 0..3 {
			let (width, _) = picture.size(index);
			for (y, row) in picture.rows(index).enumerate() {
				let want = &expected[at..at + width];
				if let Some(x) = row.iter().zip(want).position(|(got, want)| got != want) {
					return Err(Error::Mismatch {
						picture: *pictures,
						detail: format!(
							"plane {index} of {}x{} first differs at ({x}, {y}): {} where the reference has {}",
							picture.width, picture.height, row[x], want[x]
						),
					});
				}
				at += width;
			}
		}
		*pictures += 1;
		Ok(true)
	};

	for (id, au) in units.iter(stream).enumerate() {
		decoder.send(au, id as u64)?;
		while next(decoder, &mut pictures)? {}
	}
	decoder.flush()?;
	while next(decoder, &mut pictures)? {}

	// Whatever the reference holds past the last picture is pictures the decoder never output.
	let mut rest = Vec::new();
	reference
		.read_to_end(&mut rest)
		.map_err(|source| io(Path::new("reference"), source))?;
	if !rest.is_empty() {
		let size = expected.len().max(1);
		return Err(Error::Count {
			decoded: pictures,
			expected: pictures + rest.len().div_ceil(size),
		});
	}
	Ok(pictures)
}

fn read_full(reader: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
	let mut filled = 0;
	while filled < buf.len() {
		match reader.read(&mut buf[filled..])? {
			0 => break,
			n => filled += n,
		}
	}
	Ok(filled)
}

fn download(url: &str, dir: &Path, path: &Path) -> Result<()> {
	fs::create_dir_all(dir).map_err(|source| io(dir, source))?;
	// A partial download never takes the archive's name, even beside a concurrent one.
	let part = path.with_extension(format!("zip.{}.part", std::process::id()));
	let fail = |reason: String| Error::Fetch {
		url: url.to_string(),
		reason,
	};
	let status = Command::new("curl")
		.args([
			"--silent",
			"--show-error",
			"--fail",
			"--location",
			"--retry",
			"3",
			"--output",
		])
		.arg(&part)
		.arg(url)
		.status()
		.map_err(|err| fail(format!("running curl: {err}")))?;
	if !status.success() {
		let _ = fs::remove_file(&part);
		return Err(fail(format!("curl {status}")));
	}
	fs::rename(&part, path).map_err(|source| io(path, source))
}

fn io(path: &Path, source: std::io::Error) -> Error {
	Error::Io {
		path: path.to_path_buf(),
		source,
	}
}

fn hex(bytes: &[u8]) -> String {
	bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
