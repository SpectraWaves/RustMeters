//! PCM interchange shared between capture and analysis. No device or UI dependencies.

mod error;
mod format;
mod frame;
mod timestamp;

pub use error::FormatError;
pub use format::Format;
pub use frame::Frame;
pub use timestamp::PacketTime;
