//! SDK-independent read-only DAW tap. No endpoint is opened implicitly.

mod bridge;
#[cfg(feature = "recording")]
mod recording;
mod server;

pub use bridge::{Bridge, CAPACITY, Transfer};
