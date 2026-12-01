//! Every in-scope conformance stream against its reference output, with no decoder: kodecs-h264's
//! parser splits the stream into access units and sizes each picture by its SPS's cropping, and
//! the reference must hold exactly those pictures. The comparison itself is checked by tampering
//! with what it is given.

use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::atomic::{AtomicUsize, Ordering};

use kodecs_h264::{Nalu, NaluType, Parser};
use kodecs_h264_harness::conformance::{self, Archive};
use kodecs_h264_harness::{Decoder, Error, Picture, Plane, Result};

/// A stand-in decoder that outputs, once flushed, one picture per access unit in decode order,
/// sized by the SPS its first slice refers to and filled from the reference output.
///
/// Its samples match the reference by construction, so [`Archive::check`] passes only when the
/// reference holds as many bytes as those pictures, each the size its SPS crops to. Decode order
/// stands in for output order because only the sizes are compared, and none of the streams
/// changes size within a coded video sequence.
struct Replay {
	parser: Parser,
	reference: Vec<u8>,
	/// Each access unit's id and picture size, in decode order.
	pending: VecDeque<(u64, usize, usize)>,
	flushed: bool,
	/// Bytes of the reference output already replayed.
	at: usize,
	picture: Vec<u8>,
}

impl Replay {
	fn new(archive: &Archive) -> Result<Self> {
		Ok(Self {
			parser: Parser::default(),
			reference: archive.reference()?,
			pending: VecDeque::new(),
			flushed: false,
			at: 0,
			picture: Vec::new(),
		})
	}
}

impl Decoder for Replay {
	fn send(&mut self, au: &[u8], id: u64) -> Result<()> {
		let mut cursor = Cursor::new(au);
		let mut size = None;
		loop {
			let nalu = match Nalu::next(&mut cursor) {
				Ok(nalu) => nalu,
				Err(kodecs_h264::Error::NoStartCode) => break,
				Err(err) => return Err(err.into()),
			};
			match nalu.header.type_ {
				NaluType::Sps => drop(self.parser.parse_sps(&nalu)?),
				NaluType::Pps => drop(self.parser.parse_pps(&nalu)?),
				kind if kind.is_slice() && size.is_none() => {
					let slice = self.parser.parse_slice_header(nalu)?;
					let pps = self.parser.get_pps(slice.header.pic_parameter_set_id);
					let rect = pps.expect("a parsed slice's PPS is known").sps.visible_rectangle();
					size = Some(((rect.max.x - rect.min.x) as usize, (rect.max.y - rect.min.y) as usize));
				}
				_ => {}
			}
		}
		let (width, height) = size.ok_or_else(|| Error::Unsupported("an access unit with no slice".into()))?;
		self.pending.push_back((id, width, height));
		Ok(())
	}

	fn flush(&mut self) -> Result<()> {
		self.flushed = true;
		Ok(())
	}

	fn receive(&mut self) -> Result<Option<Picture<'_>>> {
		if !self.flushed {
			return Ok(None);
		}
		let Some((id, width, height)) = self.pending.pop_front() else {
			return Ok(None);
		};
		let (luma, chroma) = (width * height, width.div_ceil(2) * height.div_ceil(2));
		// Past the reference's end the picture is zeros, which the check reports as one the
		// reference lacks.
		let end = (self.at + luma + 2 * chroma).min(self.reference.len());
		self.picture.clear();
		self.picture.extend_from_slice(&self.reference[self.at.min(end)..end]);
		self.picture.resize(luma + 2 * chroma, 0);
		self.at += luma + 2 * chroma;

		let (y, uv) = self.picture.split_at(luma);
		let (u, v) = uv.split_at(chroma);
		Ok(Some(Picture {
			id,
			width,
			height,
			planes: [
				Plane { data: y, stride: width },
				Plane {
					data: u,
					stride: width.div_ceil(2),
				},
				Plane {
					data: v,
					stride: width.div_ceil(2),
				},
			],
		}))
	}
}

fn archive(name: &str) -> Archive {
	let stream = conformance::stream(name).unwrap_or_else(|| panic!("{name} is a conformance stream"));
	Archive::open(stream).unwrap_or_else(|err| panic!("{name}: {err}"))
}

/// Every stream splits into access units whose pictures, sized by their SPSes, are exactly the
/// reference output.
#[test]
fn streams() {
	let streams = conformance::streams();
	// Inflating every archive dominates, so spread the streams over the cores.
	let next = AtomicUsize::new(0);
	let workers = std::thread::available_parallelism().map_or(1, usize::from);
	let mut failed: Vec<String> = std::thread::scope(|scope| {
		let workers: Vec<_> = (0..workers)
			.map(|_| {
				scope.spawn(|| {
					let mut failed = Vec::new();
					while let Some(&stream) = streams.get(next.fetch_add(1, Ordering::Relaxed)) {
						let result =
							Archive::open(stream).and_then(|archive| archive.check(&mut Replay::new(&archive)?));
						if let Err(err) = result {
							failed.push(format!("{}: {err}", stream.name()));
						}
					}
					failed
				})
			})
			.collect();
		workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
	});
	failed.sort();
	assert!(failed.is_empty(), "{} streams:\n{}", failed.len(), failed.join("\n"));
}

/// A picture's id, size, and planes, packed.
type Owned = (u64, usize, usize, [Vec<u8>; 3]);

/// A decoder with one sample of one picture changed, or its last picture dropped.
struct Tampered<D> {
	inner: D,
	/// The output picture whose first chroma sample to change, if any.
	change: Option<usize>,
	drop_last: bool,
	pictures: usize,
	/// The last picture the inner decoder output, held back until the next shows it was not the
	/// last.
	held: Option<Owned>,
	/// The picture `receive` last returned.
	out: Option<Owned>,
	flushed: bool,
}

impl<D> Tampered<D> {
	fn new(inner: D, change: Option<usize>, drop_last: bool) -> Self {
		Self {
			inner,
			change,
			drop_last,
			pictures: 0,
			held: None,
			out: None,
			flushed: false,
		}
	}
}

impl<D: Decoder> Decoder for Tampered<D> {
	fn send(&mut self, au: &[u8], id: u64) -> Result<()> {
		self.inner.send(au, id)
	}

	fn flush(&mut self) -> Result<()> {
		self.flushed = true;
		self.inner.flush()
	}

	fn receive(&mut self) -> Result<Option<Picture<'_>>> {
		self.out = loop {
			let next = self.inner.receive()?.map(|picture| {
				let planes = [0, 1, 2].map(|index| picture.rows(index).flatten().copied().collect::<Vec<_>>());
				(picture.id, picture.width, picture.height, planes)
			});
			match next {
				Some(mut next) => {
					if self.change == Some(self.pictures) {
						next.3[1][0] ^= 1;
					}
					self.pictures += 1;
					// The first picture stays held until another shows it was not the last.
					if let Some(previous) = self.held.replace(next) {
						break Some(previous);
					}
				}
				None if self.flushed && !self.drop_last => break self.held.take(),
				None => break None,
			}
		};
		Ok(self.out.as_ref().map(|(id, width, height, planes)| Picture {
			id: *id,
			width: *width,
			height: *height,
			planes: [0, 1, 2].map(|index| Plane {
				data: &planes[index],
				stride: if index == 0 { *width } else { width.div_ceil(2) },
			}),
		}))
	}
}

/// The check catches one changed sample, naming its picture, and a missing last picture.
#[test]
fn tampered() {
	let archive = archive("BA1_Sony_D");
	let tampered = |change, drop_last| Tampered::new(Replay::new(&archive).unwrap(), change, drop_last);
	assert_eq!(archive.check(&mut tampered(None, false)).unwrap(), 17);
	match archive.check(&mut tampered(Some(5), false)) {
		Err(Error::Mismatch { picture: 5, .. }) => {}
		other => panic!("expected picture 5 to differ, got {other:?}"),
	}
	match archive.check(&mut tampered(None, true)) {
		Err(Error::Count {
			decoded: 16,
			expected: 17,
		}) => {}
		other => panic!("expected a missing picture, got {other:?}"),
	}
}
