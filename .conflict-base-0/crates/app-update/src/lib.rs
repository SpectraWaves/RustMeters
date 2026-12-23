mod manifest;
mod state;

pub use manifest::{AssetKind, Channel, Manifest, ManifestAsset};
pub use state::{StateStore, UpdateState};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("update I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid manifest: {0}")]
    Manifest(String),
    #[error("invalid update state: {0}")]
    State(String),
}

pub type Result<T> = std::result::Result<T, Error>;
