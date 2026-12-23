//! Per-user, metadata-only discovery for independent VST3 instances.
use std::{fs, io, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Instance {
    pub id: String,
    pub port: u16,
    pub sample_rate: u32,
}

fn directory() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_RUNTIME_DIR"))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join(".cache")
        });
    base.join("minimeters-craft").join("vst3")
}

pub struct Registration(PathBuf);
impl Registration {
    pub fn heartbeat(&self) -> io::Result<()> {
        fs::File::options()
            .write(true)
            .open(&self.0)?
            .set_modified(std::time::SystemTime::now())
    }
    pub fn new(instance: &Instance) -> io::Result<Self> {
        if instance.id.is_empty()
            || instance.id.len() > 96
            || !instance
                .id
                .bytes()
                .all(|c| c.is_ascii_hexdigit() || c == b'-')
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid instance ID",
            ));
        }
        let dir = directory();
        fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        let path = dir.join(format!("{}.instance", instance.id));
        fs::write(
            &path,
            format!("{}\n{}\n", instance.port, instance.sample_rate),
        )?;
        Ok(Self(path))
    }
}
impl Drop for Registration {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn instances() -> Vec<Instance> {
    let Ok(files) = fs::read_dir(directory()) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for file in files.flatten().take(256) {
        let path = file.path();
        if path.extension().and_then(|v| v.to_str()) != Some("instance") {
            continue;
        }
        let Ok(metadata) = file.metadata() else {
            continue;
        };
        if metadata
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|age| age.as_secs() > 6)
        {
            continue;
        }
        if metadata.len() > 128 {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let mut lines = text.lines();
        let Some(port) = lines
            .next()
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|v| *v > 0)
        else {
            continue;
        };
        let Some(sample_rate) = lines
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| (8000..=384000).contains(v))
        else {
            continue;
        };
        result.push(Instance {
            id: path.file_stem().unwrap().to_string_lossy().into(),
            port,
            sample_rate,
        });
    }
    result.sort_by(|a, b| a.id.cmp(&b.id));
    result
}
