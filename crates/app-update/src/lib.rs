pub mod download;
pub mod github;
pub mod install;
pub mod verify;
pub mod worker;

mod manifest;
mod state;

pub use manifest::{AssetKind, Channel, Manifest, ManifestAsset};
pub use state::{StateStore, UpdateState};
pub use worker::{UpdateEvent, should_check, spawn_check, spawn_download};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("update I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid manifest: {0}")]
    Manifest(String),
    #[error("invalid update state: {0}")]
    State(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("signature error: {0}")]
    Signature(String),
    #[error("integrity check failed: {0}")]
    Integrity(String),
}

pub type Result<T> = std::result::Result<T, Error>;
