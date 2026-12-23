//! PCM-to-meter pipeline. The renderer only borrows complete immutable results.
#![forbid(unsafe_code)]

mod config;
mod history;
mod meters;
mod scheduler;
mod snapshot;
mod transport;
mod worker;

pub use config::{AnalysisConfig, Channel};
pub use dsp_core::Window;
pub use scheduler::Analyzer;
pub use snapshot::{Column, Header, Levels, Snapshot};
pub use worker::{Metrics, Worker};
