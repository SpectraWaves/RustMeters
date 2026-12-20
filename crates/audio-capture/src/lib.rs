//! Device control runs off the UI thread. The PCM path is a bounded SPSC.
//! Modular provider architecture supports OS output loopback, hardware inputs,
//! per-application/DAW process loopback, direct DAW IPC bridge, and live routing.
mod backend;
mod clock;
mod conversion;
mod cpal_input;
mod daw_bridge;
mod device;
#[cfg(target_os = "linux")]
mod linux;
mod metrics;
mod provider;
mod routing;
mod supervisor;
mod transport;
#[cfg(windows)]
mod windows;

pub use backend::{Backend, Session};
pub use device::{
    DEFAULT_DAW_BRIDGE_PORT, Device, Source, SourceAccessPolicy, SourceCategory,
};
pub use metrics::Metrics;
pub use provider::{
    AudioSourceProvider, CpalInputProvider, DawBridgeProvider, SourceRegistry, StreamInfo,
    SyntheticProvider,
};
#[cfg(windows)]
pub use provider::{WasapiLoopbackProvider, WasapiProcessProvider};
pub use routing::{AtomicRouting, ChannelRouting};
pub use supervisor::{Capture, State, Status};
pub use transport::{AudioSink, CAPACITY};
