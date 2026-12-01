//! Every in-scope conformance stream through each decoder, bit for bit against its reference
//! output.

use std::sync::OnceLock;

use kodecs_h264_harness::conformance::{self, Archive};
use kodecs_h264_harness::{Decoder, Error, Picture, Plane, Result, ffmpeg::Ffmpeg, openh264::OpenH264};

/// The streams FFmpeg fails: those with several slice groups (FMO), which FFmpeg lacks, and
/// which kodecs-h264's parser cannot yet split into access units either.
const FFMPEG_FAILS: &[&str] = &["FM1_BT_B", "FM1_FT_E", "FM2_SVA_C"];

/// The streams OpenH264 fails. Most output a picture before one that precedes it in output
/// order, since OpenH264 guesses how far to reorder rather than following the DPB; the
/// `decoding state 0x4` ones (`dsBitstreamError`) use High profile tools it lacks; and it lacks
/// slice groups as FFmpeg does.
const OPENH264_FAILS: &[&str] = &[
	"brcm_freh3",
	"brcm_freh8",
	"brcm_freh9",
	"CABA3_Sony_C",
	"CABA3_SVA_B",
	"cabac_mot_frm0_full",
	"CABACI3_Sony_B",
	"CABAST3_Sony_E",
	"CABASTBR3_Sony_B",
	"CACQP3_Sony_D",
	"CANL3_Sony_C",
	"CAPM3_Sony_D",
	"cavlc_mot_frm0_full_B",
	"CAWP5_TOSHIBA_E",
	"CVBS3_Sony_C",
	"CVSE3_Sony_H",
	"CVSEFDFT3_Sony_E",
	"CVWP2_TOSHIBA_E",
	"CVWP3_TOSHIBA_E",
	"CVWP5_TOSHIBA_E",
	"FM1_BT_B",
	"FM1_FT_E",
	"FM2_SVA_C",
	"freh1_b",
	"freh12_b",
	"freh2_b",
	"FRExt_MMCO4_Sony_B",
	"FRExt1_Panasonic_D",
	"FRExt3_Panasonic_E",
	"HCAFR2_HHI_A",
	"HCBP1_HHI_A",
	"HCBP2_HHI_A",
	"HCHP1_HHI_B",
	"HCHP2_HHI_A",
	"HCMP1_HHI_A",
	"HPCA_BRCM_C",
	"HPCADQ_BRCM_B",
	"HPCALQ_BRCM_B",
	"HPCANL_BRCM_C",
	"HPCAQ2LQ_BRCM_B",
	"HPCV_BRCM_A",
	"HPCVNL_BRCM_A",
	"MR3_TANDBERG_B",
	"MR4_TANDBERG_C",
	"MR5_TANDBERG_C",
	"SL1_SVA_B",
];

/// Every archive, fetched once for all the tests in this binary.
fn archives() -> &'static [Archive] {
	static ARCHIVES: OnceLock<Vec<Archive>> = OnceLock::new();
	ARCHIVES.get_or_init(|| {
		let streams = conformance::streams();
		// The ITU serves each download slowly, so a cold cache fetches several at once.
		let next = std::sync::atomic::AtomicUsize::new(0);
		let mut fetched: Vec<_> = std::thread::scope(|scope| {
			let workers: Vec<_> = (0..8)
				.map(|_| {
					scope.spawn(|| {
						let mut fetched = Vec::new();
						loop {
							let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
							let Some(&stream) = streams.get(index) else {
								return fetched;
							};
							fetched.push((index, Archive::fetch(stream)));
						}
					})
				})
				.collect();
			workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
		});
		fetched.sort_by_key(|(index, _)| *index);

		let mut archives = Vec::new();
		let mut errors = Vec::new();
		for (index, archive) in fetched {
			match archive {
				Ok(archive) => archives.push(archive),
				Err(err) => errors.push(format!("{}: {err}", streams[index].name())),
			}
		}
		assert!(
			errors.is_empty(),
			"fetching conformance streams failed:\n{}",
			errors.join("\n")
		);
		archives
	})
}

/// Checks every stream with a fresh decoder, failing on any stream outside `fails` that fails,
/// and on any inside it that passes, so the list stays exact.
fn check<D: Decoder>(new: impl Fn() -> Result<D>, fails: &[&str]) {
	let mut unexpected = Vec::new();
	for archive in archives() {
		let name = archive.stream.name();
		let result = new().and_then(|mut decoder| archive.check(&mut decoder));
		match (result, fails.contains(&name)) {
			(Ok(_), false) | (Err(_), true) => {}
			(Ok(pictures), true) => unexpected.push(format!(
				"{name}: decoded all {pictures} pictures, but is listed as failing"
			)),
			(Err(err), false) => unexpected.push(format!("{name}: {err}")),
		}
	}
	assert!(
		unexpected.is_empty(),
		"{} streams:\n{}",
		unexpected.len(),
		unexpected.join("\n")
	);
}

#[test]
fn ffmpeg() {
	check(Ffmpeg::new, FFMPEG_FAILS);
}

#[test]
fn openh264() {
	check(OpenH264::new, OPENH264_FAILS);
}

/// A picture's id, size, and planes, packed.
type Owned = (u64, usize, usize, [Vec<u8>; 3]);

/// FFmpeg with one sample of one picture changed, or its last picture dropped.
struct Tampered {
	inner: Ffmpeg,
	/// The output picture whose first chroma sample to change, if any.
	change: Option<usize>,
	drop_last: bool,
	pictures: usize,
	/// The last picture FFmpeg output, held back until the next shows it was not the last.
	held: Option<Owned>,
	/// The picture `receive` last returned.
	out: Option<Owned>,
	flushed: bool,
}

impl Tampered {
	fn new(change: Option<usize>, drop_last: bool) -> Self {
		Self {
			inner: Ffmpeg::new().unwrap(),
			change,
			drop_last,
			pictures: 0,
			held: None,
			out: None,
			flushed: false,
		}
	}
}

impl Decoder for Tampered {
	fn send(&mut self, au: &[u8], id: u64) -> Result<()> {
		self.inner.send(au, id)
	}

	fn flush(&mut self) -> Result<()> {
		self.flushed = true;
		self.inner.flush()
	}

	fn receive(&mut self) -> Result<Option<Picture<'_>>> {
		let next = self.inner.receive()?.map(|picture| {
			let planes = [0, 1, 2].map(|index| picture.rows(index).flatten().copied().collect::<Vec<_>>());
			(picture.id, picture.width, picture.height, planes)
		});
		self.out = match next {
			Some(mut next) => {
				if self.change == Some(self.pictures) {
					next.3[1][0] ^= 1;
				}
				self.pictures += 1;
				self.held.replace(next)
			}
			None if self.flushed && !self.drop_last => self.held.take(),
			None => None,
		};
		Ok(self.out.as_ref().map(|(id, width, height, planes)| Picture {
			id: *id,
			width: *width,
			height: *height,
			planes: [0, 1, 2].map(|index| Plane {
				data: &planes[index],
				stride: if index == 0 { *width } else { width / 2 },
			}),
		}))
	}
}

/// The check catches one changed sample, naming its picture, and a missing last picture.
#[test]
fn tampered() {
	let archive = archives()
		.iter()
		.find(|archive| archive.stream.name() == "BA1_Sony_D")
		.unwrap();
	assert_eq!(archive.check(&mut Tampered::new(None, false)).unwrap(), 17);
	match archive.check(&mut Tampered::new(Some(5), false)) {
		Err(Error::Mismatch { picture: 5, .. }) => {}
		other => panic!("expected picture 5 to differ, got {other:?}"),
	}
	match archive.check(&mut Tampered::new(None, true)) {
		Err(Error::Count {
			decoded: 16,
			expected: 17,
		}) => {}
		other => panic!("expected a missing picture, got {other:?}"),
	}
}
