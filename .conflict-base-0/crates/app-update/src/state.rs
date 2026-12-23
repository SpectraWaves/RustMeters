use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

// Update preferences and bookkeeping live next to settings.toml on purpose:
// Settings is a strict v1 schema meant to stay readable by older binaries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateState {
    pub enabled: bool,
    pub include_prereleases: bool,
    // Epoch seconds; the 12-hour check gate only needs differences.
    pub last_checked_at: Option<u64>,
    pub skipped_version: Option<String>,
    pub pending_attempts: u32,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            enabled: true,
            include_prereleases: false,
            last_checked_at: None,
            skipped_version: None,
            pending_attempts: 0,
        }
    }
}

#[derive(Debug)]
pub struct StateStore(PathBuf);

impl StateStore {
    pub fn new(profile_dir: impl Into<PathBuf>) -> Self {
        Self(profile_dir.into().join("update-state.toml"))
    }

    pub fn load(&self) -> Result<UpdateState, crate::Error> {
        match fs::read_to_string(&self.0) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(UpdateState::default()),
            Err(e) => Err(crate::Error::Io(e)),
            Ok(text) => {
                toml::from_str(&text).map_err(|e| crate::Error::State(e.to_string()))
            }
        }
    }

    pub fn save(&self, state: &UpdateState) -> Result<(), crate::Error> {
        let text = toml::to_string_pretty(state)
            .map_err(|e| crate::Error::State(e.to_string()))?;
        let Some(parent) = self.0.parent() else {
            return Err(crate::Error::State("missing parent directory".into()));
        };
        fs::create_dir_all(parent)?;
        let mut pending = tempfile::NamedTempFile::new_in(parent)?;
        pending.write_all(text.as_bytes())?;
        pending.as_file().sync_all()?;
        pending.persist(&self.0).map_err(|e| e.error)?;
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_loads_defaults_with_updates_on() {
        let dir = tempfile::tempdir().unwrap();
        let store = StateStore::new(dir.path());
        let state = store.load().unwrap();
        assert_eq!(state, UpdateState::default());
        assert!(state.enabled);
    }

    #[test]
    fn state_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let store = StateStore::new(dir.path());
        let mut state = UpdateState::default();
        state.enabled = false;
        state.include_prereleases = true;
        state.last_checked_at = Some(1_766_000_000);
        state.skipped_version = Some("0.2.0".into());
        state.pending_attempts = 2;
        store.save(&state).unwrap();
        assert_eq!(store.load().unwrap(), state);
        assert_eq!(store.path().file_name().unwrap(), "update-state.toml");
    }

    #[test]
    fn partial_file_fills_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = StateStore::new(dir.path());
        fs::write(store.path(), "enabled = false\n").unwrap();
        let state = store.load().unwrap();
        assert!(!state.enabled);
        assert!(!state.include_prereleases);
        assert_eq!(state.pending_attempts, 0);
    }

    #[test]
    fn corrupt_file_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let store = StateStore::new(dir.path());
        fs::write(store.path(), "enabled = \"yes\"\n").unwrap();
        assert!(store.load().is_err());
    }
}
