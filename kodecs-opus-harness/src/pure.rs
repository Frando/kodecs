//! opus-pure behind the harness's traits.

use opus_pure::multistream::ChannelLayout;

use crate::{Application, Decode, DecoderConfig, Encode, EncoderConfig, Error, Signal};

/// The closest [`Error`] to one of opus-pure's.
fn error(err: opus_pure::Error) -> Error {
	match err {
		opus_pure::Error::InvalidArgument(_) => Error::BadArg,
		opus_pure::Error::BufferTooSmall { .. } => Error::BufferTooSmall,
		opus_pure::Error::InvalidPacket(_) | opus_pure::Error::InvalidStream(_) => Error::InvalidPacket,
		_ => Error::Internal,
	}
}

pub(crate) struct Decoder {
	inner: opus_pure::OpusMSDecoder,
	channels: usize,
}

impl Decoder {
	/// opus-pure decodes only the standard family 0 and 1 layouts, so any other mapping is
	/// unimplemented.
	pub(crate) fn new(config: &DecoderConfig) -> Result<Self, Error> {
		let channels = config.mapping.table.len();
		let family = [0, 1]
			.into_iter()
			.find(|&family| {
				ChannelLayout::surround(channels, family).is_ok_and(|layout| {
					layout.nb_streams == usize::from(config.mapping.streams)
						&& layout.nb_coupled_streams == usize::from(config.mapping.coupled)
						&& layout.mapping == config.mapping.table
				})
			})
			.ok_or(Error::Unimplemented)?;
		let rate = i32::try_from(config.sample_rate).map_err(|_| Error::BadArg)?;
		let mut inner = opus_pure::OpusMSDecoder::new(rate, channels, family).map_err(error)?;
		for stream in inner.streams_mut() {
			stream.gain_q8 = config.gain.into();
		}
		Ok(Self { inner, channels })
	}
}

impl Decode for Decoder {
	fn decode(&mut self, packet: &[u8], pcm: &mut [f32]) -> Result<usize, Error> {
		let frame_size = pcm.len() / self.channels;
		self.inner.decode(packet, frame_size, pcm).map_err(error)
	}

	fn reset(&mut self) -> Result<(), Error> {
		self.inner.reset_state().map_err(error)
	}
}

pub(crate) struct Encoder {
	inner: opus_pure::OpusEncoder,
	channels: usize,
}

impl Encoder {
	pub(crate) fn new(config: &EncoderConfig) -> Result<Self, Error> {
		let application = match config.application {
			Application::Voip => opus_pure::Application::Voip,
			Application::Audio => opus_pure::Application::Audio,
			_ => return Err(Error::Unimplemented),
		};
		let rate = i32::try_from(config.sample_rate).map_err(|_| Error::BadArg)?;
		let channels = config.channels.into();
		let mut inner = opus_pure::OpusEncoder::new(rate, channels, application).map_err(error)?;
		inner.bitrate_bps = i32::try_from(config.bitrate).map_err(|_| Error::BadArg)?;
		inner.use_dtx = config.dtx;
		inner.signal_type = match config.signal {
			Signal::Auto => None,
			Signal::Voice => Some(opus_pure::Signal::Voice),
			Signal::Music => Some(opus_pure::Signal::Music),
			_ => return Err(Error::Unimplemented),
		};
		Ok(Self { inner, channels })
	}
}

impl Encode for Encoder {
	fn encode(&mut self, pcm: &[f32], packet: &mut [u8]) -> Result<usize, Error> {
		if !pcm.len().is_multiple_of(self.channels) {
			return Err(Error::BadArg);
		}
		self.inner.encode(pcm, pcm.len() / self.channels, packet).map_err(error)
	}

	fn reset(&mut self) -> Result<(), Error> {
		self.inner.reset_state().map_err(error)
	}
}
