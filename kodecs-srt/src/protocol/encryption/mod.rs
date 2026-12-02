//! HaiCrypt, SRT's AES-CTR payload encryption, and the key refreshes that rotate its keys.

pub mod key;
pub mod stream;

use std::fmt::Debug;

use crate::{packet::*, settings::*};

use stream::KeyMaterialError;

#[derive(Debug, Eq, PartialEq)]
pub enum DecryptionError {
	/// A plaintext packet on an encrypted connection.
	UnexpectedUnencryptedPacket,
	/// An encrypted packet on a plaintext connection.
	UnexpectedEncryptedPacket,
	/// An encrypted packet under a key the peer never sent.
	DecryptionFailure,
}

#[derive(Debug)]
pub struct Decryption(Option<CipherSettings>);

impl Decryption {
	pub fn new(settings: Option<CipherSettings>) -> Self {
		Self(settings)
	}

	/// Decrypts `packet` in place, returning the bytes it decrypted.
	pub fn decrypt(&self, packet: &mut DataPacket) -> Result<usize, DecryptionError> {
		use DecryptionError::*;
		match (packet.encryption, &self.0) {
			(DataEncryption::None, None) => Ok(0),
			(DataEncryption::None, Some(_)) => Err(UnexpectedUnencryptedPacket),
			(DataEncryption::Even | DataEncryption::Odd, None) => Err(UnexpectedEncryptedPacket),
			(selected_sek, Some(cipher)) => {
				let mut data = packet.payload.to_vec();
				let bytes = cipher
					.stream_keys
					.apply(selected_sek, packet.seq_number, &mut data)
					.ok_or(DecryptionFailure)?;
				packet.encryption = DataEncryption::None;
				packet.payload = data.into();
				Ok(bytes)
			}
		}
	}

	/// Takes the keys a peer's key refresh request carries, returning the response that
	/// acknowledges them.
	pub fn refresh_key_material(
		&mut self,
		keying_material: KeyingMaterialMessage,
	) -> Result<KeyingMaterialMessage, KeyMaterialError> {
		let cipher = self.0.as_mut().ok_or(KeyMaterialError::NoKeys)?;
		cipher.stream_keys.refresh(&keying_material)?;
		Ok(keying_material)
	}
}

#[derive(Debug)]
pub struct Encryption(Option<EncryptionState>);

#[derive(Debug)]
struct EncryptionState {
	cipher: CipherSettings,
	active_sek: DataEncryption,
	packets_until_pre_announcement: usize,
	packets_until_transmit: usize,
	packets_until_key_switch: usize,
	last_key_material: Option<KeyingMaterialMessage>,
}

impl EncryptionState {
	fn try_encrypt_packet(&mut self, packet: &mut DataPacket) -> Option<usize> {
		let mut data = packet.payload.to_vec();
		let bytes = self
			.cipher
			.stream_keys
			.apply(self.active_sek, packet.seq_number, &mut data)?;
		packet.encryption = self.active_sek;
		packet.payload = data.into();
		Some(bytes)
	}

	fn try_schedule_pre_announcement(&mut self) {
		if self.packets_until_pre_announcement == 0 {
			self.packets_until_pre_announcement = self.cipher.key_refresh.period();
			self.packets_until_transmit = 0;

			if self.last_key_material.is_none() {
				self.last_key_material = self.cipher.stream_keys.commission_next_key(self.active_sek);
			}
		}
	}

	fn try_send_key_material(&mut self) -> Option<KeyingMaterialMessage> {
		let km = self.last_key_material.as_ref()?;
		if self.packets_until_transmit == 0 {
			self.packets_until_transmit = std::cmp::min(self.cipher.key_refresh.pre_announcement_period(), 1_000);
			Some(km.clone())
		} else {
			self.packets_until_transmit -= 1;
			None
		}
	}

	fn try_switch_stream_keys(&mut self) {
		use DataEncryption::*;
		if self.packets_until_key_switch == 0 {
			self.packets_until_key_switch = self.cipher.key_refresh.period();
			if self.last_key_material.is_none() {
				self.active_sek = match self.active_sek {
					Even => Odd,
					Odd => Even,
					None => None,
				};
			}
		}
	}
}

impl Encryption {
	pub fn new(settings: Option<CipherSettings>) -> Self {
		Self(settings.map(|cipher| EncryptionState {
			active_sek: cipher.stream_keys.initial_key(),
			packets_until_pre_announcement: cipher.key_refresh.period() - cipher.key_refresh.pre_announcement_period(),
			packets_until_transmit: 0,
			packets_until_key_switch: cipher.key_refresh.period(),
			last_key_material: None,
			cipher,
		}))
	}

	/// Encrypts `packet` in place, returning the bytes it encrypted and any key material to
	/// announce to the peer now.
	pub fn encrypt(&mut self, packet: &mut DataPacket) -> (usize, Option<KeyingMaterialMessage>) {
		let Some(this) = &mut self.0 else {
			return (0, None);
		};

		// Initialization selects an installed slot and rotation only replaces the inactive slot.
		let bytes = this
			.try_encrypt_packet(packet)
			.expect("active encryption key must be installed");

		this.try_schedule_pre_announcement();
		this.try_switch_stream_keys();
		let km = this.try_send_key_material();

		this.packets_until_pre_announcement -= 1;
		this.packets_until_key_switch -= 1;

		(bytes, km)
	}

	/// Stops announcing key material once the peer echoes it back.
	pub fn handle_key_refresh_response(
		&mut self,
		keying_material: KeyingMaterialMessage,
	) -> Result<(), KeyMaterialError> {
		use KeyMaterialError::*;
		let this = self.0.as_mut().ok_or(NoKeys)?;
		match &this.last_key_material {
			Some(expected) if *expected == keying_material => {
				this.packets_until_transmit = 0;
				this.last_key_material = None;
				Ok(())
			}
			_ => Err(InvalidRefreshResponse(keying_material)),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn key_settings() -> KeySettings {
		KeySettings {
			key_size: KeySize::AES192,
			passphrase: Passphrase::try_from("1234567890".to_string()).unwrap(),
		}
	}

	fn new_settings() -> CipherSettings {
		CipherSettings::new_random(&key_settings(), &Default::default())
	}

	fn data_packet(encryption: DataEncryption, payload: &str) -> DataPacket {
		DataPacket {
			seq_number: SeqNumber::new_truncate(3),
			message_loc: PacketLocation::ONLY,
			in_order_delivery: false,
			encryption,
			retransmitted: false,
			message_number: MsgNumber::new_truncate(1),
			timestamp: TimeStamp::MIN,
			dest_sockid: SocketId(0),
			payload: bytes::Bytes::copy_from_slice(payload.as_bytes()),
		}
	}

	fn encrypt(encryption: &mut Encryption, packet: &DataPacket) -> (DataPacket, Option<KeyingMaterialMessage>) {
		let mut packet = packet.clone();
		let (_, km) = encryption.encrypt(&mut packet);
		(packet, km)
	}

	fn decrypt(decryption: &Decryption, packet: &DataPacket) -> Result<DataPacket, DecryptionError> {
		let mut packet = packet.clone();
		decryption.decrypt(&mut packet)?;
		Ok(packet)
	}

	#[test]
	fn round_trip() {
		let settings = new_settings();
		let original_packet = data_packet(DataEncryption::None, "test round_trip");

		let mut encryption = Encryption::new(Some(settings.clone()));
		let mut encrypted_packet = original_packet.clone();
		let (bytes, key_material) = encryption.encrypt(&mut encrypted_packet);
		assert_eq!(bytes, original_packet.payload.len());
		assert_ne!(encrypted_packet, original_packet);
		assert_eq!(key_material, None);

		let decryption = Decryption::new(Some(settings));
		let mut decrypted_packet = encrypted_packet;
		assert_eq!(
			decryption.decrypt(&mut decrypted_packet),
			Ok(original_packet.payload.len())
		);
		assert_eq!(decrypted_packet, original_packet);
	}

	#[test]
	fn decryption_failure() {
		use DecryptionError::*;
		let with_keys = || Decryption::new(Some(new_settings()));
		let without_keys = || Decryption::new(None);
		let new_packet = |encryption| data_packet(encryption, "test decryption_failure");

		let packet = new_packet(DataEncryption::None);
		assert_eq!(decrypt(&with_keys(), &packet), Err(UnexpectedUnencryptedPacket));
		assert_eq!(decrypt(&without_keys(), &packet), Ok(packet));

		for sek in [DataEncryption::Even, DataEncryption::Odd] {
			let packet = new_packet(sek);
			assert_eq!(decrypt(&without_keys(), &packet), Err(UnexpectedEncryptedPacket));
		}
	}

	#[test]
	fn refresh_key_material() {
		let settings = CipherSettings {
			key_refresh: KeyMaterialRefreshSettings::new(3_000, 1_000).unwrap(),
			..new_settings()
		};
		let mut encryption = Encryption::new(Some(settings.clone()));
		let mut decryption = Decryption::new(Some(settings.clone()));
		let original_packet = data_packet(DataEncryption::None, "test refresh_key_material");

		let count = settings.key_refresh.period() - settings.key_refresh.pre_announcement_period();
		for i in 0..count {
			let (packet, km) = encrypt(&mut encryption, &original_packet);
			assert_eq!(km, None);
			assert_eq!(packet.encryption, DataEncryption::Even, "{i:?}");
		}

		let (first_packet, km) = encrypt(&mut encryption, &original_packet);
		assert_eq!(first_packet.encryption, DataEncryption::Even);

		let key_material = km.unwrap();
		assert_eq!(
			decryption.refresh_key_material(key_material.clone()),
			Ok(key_material.clone())
		);

		assert_eq!(encryption.handle_key_refresh_response(key_material.clone()), Ok(()));
		// A second, stale response is refused.
		assert_eq!(
			encryption.handle_key_refresh_response(key_material.clone()),
			Err(KeyMaterialError::InvalidRefreshResponse(key_material))
		);

		for i in 0..settings.key_refresh.pre_announcement_period() {
			let (packet, km) = encrypt(&mut encryption, &original_packet);
			assert_eq!(km, None, "{i:?}");
			assert_eq!(packet.encryption, DataEncryption::Even);
		}

		let (second_packet, km) = encrypt(&mut encryption, &original_packet);
		assert_eq!(km, None);
		assert_eq!(second_packet.encryption, DataEncryption::Odd);

		assert_eq!(decrypt(&decryption, &first_packet), Ok(original_packet.clone()));
		assert_eq!(decrypt(&decryption, &second_packet), Ok(original_packet.clone()));

		let count = settings.key_refresh.period() - settings.key_refresh.pre_announcement_period();
		for _ in 1..count - 1 {
			let (packet, km) = encrypt(&mut encryption, &original_packet);
			assert_eq!(km, None);
			assert_eq!(packet.encryption, DataEncryption::Odd);
		}

		let (third_packet, km) = encrypt(&mut encryption, &original_packet);
		assert_eq!(third_packet.encryption, DataEncryption::Odd);

		let key_material = km.unwrap();
		assert_eq!(decryption.refresh_key_material(key_material.clone()), Ok(key_material));
		assert_eq!(decrypt(&decryption, &third_packet), Ok(original_packet));
	}

	#[test]
	fn retry_refresh_key_material() {
		let settings = CipherSettings {
			key_refresh: KeyMaterialRefreshSettings::new(44_000, 20_000).unwrap(),
			..new_settings()
		};
		let mut encryption = Encryption::new(Some(settings.clone()));
		let original_packet = data_packet(DataEncryption::None, "test refresh_key_material");

		let mut km_resp = None;
		let count = (0..settings.key_refresh.period() - 10_000)
			.filter_map(|_| {
				let (_, km) = encrypt(&mut encryption, &original_packet);
				if let Some(km) = &km {
					km_resp = Some(km.clone());
				}
				km
			})
			.count();

		assert_eq!(count, 10);

		encryption.handle_key_refresh_response(km_resp.unwrap()).unwrap();

		let count = (0..10_000 + (settings.key_refresh.period() - settings.key_refresh.pre_announcement_period()))
			.filter_map(|_| encrypt(&mut encryption, &original_packet).1)
			.count();

		// none received after the response
		assert_eq!(count, 0);
	}
}
