//! SDK-independent read-only DAW tap. No endpoint is opened implicitly.

mod bridge;
#[cfg(feature = "recording")]
mod recording;

pub use bridge::{Bridge, CAPACITY, Transfer};
