use crate::UpdateState;
use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
    process::{Child, Command},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    Inno,
    Portable,
}

// Inno Setup leaves its uninstaller beside the exe; portable zips do not.
pub fn detect_install_kind(exe_dir: &Path) -> InstallKind {
    if exe_dir.join("unins000.exe").exists() {
        InstallKind::Inno
    } else {
        InstallKind::Portable
    }
}

fn backup_path(current_exe: &Path) -> PathBuf {
    let mut name = current_exe.file_name().unwrap_or_default().to_os_string();
    name.push(".bak");
    current_exe.with_file_name(name)
}

/// Extracts `desktop.exe` from a portable zip to `dest`.
pub fn extract_portable_exe(zip_path: &Path, dest: &Path) -> Result<PathBuf, crate::Error> {
    let file = File::open(zip_path)?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| crate::Error::Integrity(format!("bad zip: {e}")))?;
    let mut entry = archive
        .by_name("desktop.exe")
        .map_err(|e| crate::Error::Integrity(format!("zip has no desktop.exe: {e}")))?;
    if entry.size() > 128 * 1024 * 1024 {
        return Err(crate::Error::Integrity(
            "portable exe entry too large".into(),
        ));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut out = File::create(dest)?;
    io::copy(&mut entry, &mut out)?;
    out.sync_all()?;
    Ok(dest.to_path_buf())
}

/// Swaps the running exe for `new_exe`, keeping the old one as `.bak`.
/// A running Windows exe cannot be overwritten, but it can be renamed.
pub fn install_portable(new_exe: &Path, current_exe: &Path) -> Result<PathBuf, crate::Error> {
    let bak = backup_path(current_exe);
    if bak.exists() {
        std::fs::remove_file(&bak)?;
    }
    std::fs::rename(current_exe, &bak)?;
    if let Err(e) = std::fs::copy(new_exe, current_exe) {
        let _ = std::fs::rename(&bak, current_exe);
        return Err(crate::Error::Io(e));
    }
    Ok(bak)
}

/// Restores the `.bak` exe produced by `install_portable`.
pub fn rollback_portable(current_exe: &Path) -> Result<(), crate::Error> {
    let bak = backup_path(current_exe);
    if !bak.exists() {
        return Err(crate::Error::Integrity(
            "no backup exe to roll back to".into(),
        ));
    }
    let bad = {
        let mut name = current_exe.file_name().unwrap_or_default().to_os_string();
        name.push(".bad");
        current_exe.with_file_name(name)
    };
    if bad.exists() {
        std::fs::remove_file(&bad)?;
    }
    if current_exe.exists() {
        std::fs::rename(current_exe, &bad)?;
    }
    std::fs::rename(&bak, current_exe)?;
    let _ = std::fs::remove_file(&bad);
    Ok(())
}

/// Launches the Inno setup silent; the caller polls the child and relaunches
/// the app after a zero exit code. UAC appears once, at spawn time.
pub fn spawn_inno_setup(setup_path: &Path) -> Result<Child, crate::Error> {
    Command::new(setup_path)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
        .spawn()
        .map_err(crate::Error::Io)
}

// Health-check bookkeeping (design Q12). `pending_attempts` lives in the
// update state: incremented before restart, cleared after first good init.
// Two stranded attempts mean the new build crashes during startup.
pub fn note_update_started(state: &mut UpdateState) {
    state.pending_attempts = state.pending_attempts.saturating_add(1);
}

pub fn should_rollback(state: &UpdateState) -> bool {
    state.pending_attempts >= 2
}

pub fn note_update_succeeded(state: &mut UpdateState) {
    state.pending_attempts = 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn detects_inno_by_uninstaller_presence() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(detect_install_kind(dir.path()), InstallKind::Portable);
        File::create(dir.path().join("unins000.exe")).unwrap();
        assert_eq!(detect_install_kind(dir.path()), InstallKind::Inno);
    }

    #[test]
    fn portable_swap_and_rollback_on_dummy_files() {
        let dir = tempfile::tempdir().unwrap();
        let current = dir.path().join("desktop.exe");
        let new = dir.path().join("new.exe");
        std::fs::write(&current, b"old").unwrap();
        std::fs::write(&new, b"new").unwrap();

        let bak = install_portable(&new, &current).unwrap();
        assert_eq!(std::fs::read(&current).unwrap(), b"new");
        assert_eq!(std::fs::read(&bak).unwrap(), b"old");

        rollback_portable(&current).unwrap();
        assert_eq!(std::fs::read(&current).unwrap(), b"old");
        assert!(!bak.exists());
    }

    #[test]
    fn rollback_without_backup_errors() {
        let dir = tempfile::tempdir().unwrap();
        let current = dir.path().join("desktop.exe");
        std::fs::write(&current, b"only").unwrap();
        assert!(rollback_portable(&current).is_err());
        assert_eq!(std::fs::read(&current).unwrap(), b"only");
    }

    #[test]
    fn pending_attempts_lifecycle() {
        let mut state = UpdateState::default();
        assert!(!should_rollback(&state));
        note_update_started(&mut state);
        assert!(!should_rollback(&state));
        note_update_started(&mut state);
        assert!(should_rollback(&state));
        note_update_succeeded(&mut state);
        assert_eq!(state.pending_attempts, 0);
        assert!(!should_rollback(&state));
    }

    #[test]
    fn extracts_desktop_exe_from_zip() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("portable.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("desktop.exe", zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"fake-exe-bytes").unwrap();
            writer.finish().unwrap();
        }
        let dest = dir.path().join("extracted/desktop.exe");
        extract_portable_exe(&zip_path, &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"fake-exe-bytes");
    }

    #[test]
    fn zip_without_desktop_exe_errors() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("other.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("readme.txt", zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"hi").unwrap();
            writer.finish().unwrap();
        }
        assert!(extract_portable_exe(&zip_path, &dir.path().join("x.exe")).is_err());
    }
}
