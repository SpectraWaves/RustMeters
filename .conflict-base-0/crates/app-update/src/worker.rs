use crate::{AssetKind, Manifest, ManifestAsset, StateStore, UpdateState};
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub const CHECK_GATE_SECS: u64 = 12 * 60 * 60;

#[derive(Debug)]
pub enum UpdateEvent {
    CheckStarted,
    UpToDate,
    UpdateAvailable(Box<Manifest>),
    DownloadProgress { received: u64, total: u64 },
    Downloaded { path: PathBuf, kind: AssetKind },
    Failed { reason: String },
}

pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The 12-hour gate: startup checks are skipped when the last successful
/// check is fresh; manual checks pass `force = true` and always run.
pub fn should_check(state: &UpdateState, now_epoch: u64, force: bool) -> bool {
    if !state.enabled && !force {
        return false;
    }
    if force {
        return true;
    }
    match state.last_checked_at {
        None => true,
        Some(last) => now_epoch.saturating_sub(last) >= CHECK_GATE_SECS,
    }
}

fn spawn<F>(body: F) -> Receiver<UpdateEvent>
where
    F: FnOnce(Sender<UpdateEvent>) + Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || body(tx));
    rx
}

fn run_check_with<F>(
    tx: &Sender<UpdateEvent>,
    current_version: &str,
    store: &StateStore,
    state: &mut UpdateState,
    now_epoch: u64,
    fetch: F,
) where
    F: FnOnce() -> Result<Vec<u8>, crate::Error>,
{
    let _ = tx.send(UpdateEvent::CheckStarted);
    let outcome = fetch()
        .and_then(|bytes| {
            let text =
                String::from_utf8(bytes).map_err(|e| crate::Error::Manifest(e.to_string()))?;
            Manifest::parse(&text)
        })
        .map(|manifest| {
            if manifest.should_offer(current_version, state.skipped_version.as_deref()) {
                UpdateEvent::UpdateAvailable(Box::new(manifest))
            } else {
                UpdateEvent::UpToDate
            }
        });
    // Stamp only after a successful fetch, so failures retry next launch.
    if outcome.is_ok() {
        state.last_checked_at = Some(now_epoch);
        let _ = store.save(state);
    }
    let _ = tx.send(match outcome {
        Ok(event) => event,
        Err(e) => UpdateEvent::Failed {
            reason: e.to_string(),
        },
    });
}

/// Spawns the check thread. `startup_delay` lets the app reach its first
/// frame before any network I/O (10-30s randomized by the caller).
pub fn spawn_check(
    current_version: String,
    mut state: UpdateState,
    profile_dir: PathBuf,
    startup_delay: Duration,
) -> Receiver<UpdateEvent> {
    spawn(move |tx| {
        if !startup_delay.is_zero() {
            std::thread::sleep(startup_delay);
        }
        let store = StateStore::new(&profile_dir);
        let channel = if state.include_prereleases {
            crate::Channel::Prerelease
        } else {
            crate::Channel::Stable
        };
        run_check_with(
            &tx,
            &current_version,
            &store,
            &mut state,
            now_epoch(),
            || {
                let client = crate::github::client()?;
                crate::github::fetch_verified_manifest(&client, channel)
            },
        );
    })
}

/// Spawns the download thread for one manifest asset.
pub fn spawn_download(asset: ManifestAsset, dest_dir: PathBuf) -> Receiver<UpdateEvent> {
    spawn(move |tx| {
        let client = match crate::github::client() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(UpdateEvent::Failed {
                    reason: e.to_string(),
                });
                return;
            }
        };
        let kind = asset.kind;
        let last_sent = std::cell::Cell::new(Instant::now() - crate::download::throttle_delay());
        let tx_progress = tx.clone();
        let outcome =
            crate::download::download_asset(&client, &asset, &dest_dir, &move |received, total| {
                if last_sent.get().elapsed() >= crate::download::throttle_delay() {
                    last_sent.set(Instant::now());
                    let _ = tx_progress.send(UpdateEvent::DownloadProgress { received, total });
                }
            });
        let _ = tx.send(match outcome {
            Ok(path) => UpdateEvent::Downloaded { path, kind },
            Err(e) => UpdateEvent::Failed {
                reason: e.to_string(),
            },
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_matrix() {
        let now = 2_000_000_000;
        let fresh = UpdateState {
            last_checked_at: Some(now - 60),
            ..Default::default()
        };
        assert!(!should_check(&fresh, now, false));
        assert!(should_check(&fresh, now, true));

        let stale = UpdateState {
            last_checked_at: Some(now - CHECK_GATE_SECS),
            ..Default::default()
        };
        assert!(should_check(&stale, now, false));

        let never = UpdateState::default();
        assert!(should_check(&never, now, false));

        let disabled = UpdateState {
            enabled: false,
            ..Default::default()
        };
        assert!(!should_check(&disabled, now, false));
        assert!(should_check(&disabled, now, true));
    }

    #[test]
    fn run_check_stamps_state_only_on_success() {
        let dir = tempfile::tempdir().unwrap();
        let store = StateStore::new(dir.path());
        let mut state = UpdateState::default();
        let (tx, rx) = std::sync::mpsc::channel();

        let empty_manifest =
            br#"{"schema_version":1,"version":"0.1.0","channel":"stable","assets":[]}"#;
        run_check_with(&tx, "0.1.0", &store, &mut state, 1234, || {
            Ok(empty_manifest.to_vec())
        });
        // Empty assets fail validation -> Failed, and no stamp.
        match rx.try_recv().unwrap() {
            UpdateEvent::CheckStarted => {}
            other => panic!("expected CheckStarted, got {other:?}"),
        }
        match rx.try_recv().unwrap() {
            UpdateEvent::Failed { .. } => {}
            other => panic!("expected Failed, got {other:?}"),
        }
        assert_eq!(state.last_checked_at, None);
    }

    #[test]
    fn run_check_reports_available_and_stamps() {
        let dir = tempfile::tempdir().unwrap();
        let store = StateStore::new(dir.path());
        let mut state = UpdateState::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let manifest = br#"{"schema_version":1,"version":"0.2.0","channel":"stable","assets":[{"kind":"inno-setup","name":"s.exe","url":"https://example.invalid/s.exe","sha256":"0000000000000000000000000000000000000000000000000000000000000000","size":1}]}"#;
        run_check_with(&tx, "0.1.0", &store, &mut state, 4321, || {
            Ok(manifest.to_vec())
        });
        match rx.try_recv().unwrap() {
            UpdateEvent::CheckStarted => {}
            other => panic!("expected CheckStarted, got {other:?}"),
        }
        match rx.try_recv().unwrap() {
            UpdateEvent::UpdateAvailable(m) => assert_eq!(m.version, "0.2.0"),
            other => panic!("expected UpdateAvailable, got {other:?}"),
        }
        assert_eq!(state.last_checked_at, Some(4321));
        assert_eq!(store.load().unwrap().last_checked_at, Some(4321));
    }
}
