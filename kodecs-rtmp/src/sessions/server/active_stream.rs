pub enum StreamState {
	Created,
	Requested,

	Publishing { stream_key: String },

	Playing { stream_key: String },

	Completed,
}

pub struct ActiveStream {
	pub current_state: StreamState,
}
