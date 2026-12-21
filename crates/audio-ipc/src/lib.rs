//! Experimental, versioned PCM framing for an already-open local byte stream.
//! The host owns stream creation, permissions and the lifetime of either endpoint.

mod protocol;
mod transport;
pub mod discovery;

pub use protocol::{MAX_FRAMES, VERSION};
pub use transport::{StreamReader, StreamWriter};
