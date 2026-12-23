use crate::Settings;
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 64 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Configuration I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("Cannot parse configuration: {0}")]
    Read(#[from] toml::de::Error),
    #[error("Cannot serialize configuration: {0}")]
    Write(#[from] toml::ser::Error),
    #[error("Invalid settings: {0}")]
    Invalid(&'static str),
}

#[derive(Debug)]
pub struct Store(PathBuf);

impl Store {
    pub fn user() -> Result<Self, Error> {
        let base = env::var_os("APPDATA")
            .or_else(|| env::var_os("XDG_CONFIG_HOME"))
            .map(PathBuf::from)
            .or_else(|| env::home_dir().map(|dir| dir.join(".config")))
            .ok_or(Error::Invalid("no configuration directory available"))?;
        Ok(Self(base.join("RustMeters")))
    }

    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self(root.into())
    }

    pub fn root(&self) -> &Path {
        &self.0
    }

    pub fn load(&self) -> Result<Settings, Error> {
        match read(&self.0.join("settings.toml")) {
            Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => {
                parse(include_str!("../../../config/default.toml"))
            }
            result => result,
        }
    }

    pub fn save(&self, settings: &Settings) -> Result<(), Error> {
        write(&self.0.join("settings.toml"), settings)
    }

    fn preset(&self, name: &str) -> Result<PathBuf, Error> {
        let valid = !name.is_empty()
            && name.len() <= 48
            && name.trim() == name
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '));
        if !valid {
            return Err(Error::Invalid("use 1–48 letters, digits, spaces, - or _"));
        }
        // Prefix also excludes reserved Windows device names such as CON and COM1.
        Ok(self.0.join("presets").join(format!("meter-{name}.toml")))
    }

    pub fn save_preset(&self, name: &str, settings: &Settings) -> Result<(), Error> {
        write(&self.preset(name)?, settings)
    }

    pub fn load_preset(&self, name: &str) -> Result<Settings, Error> {
        read(&self.preset(name)?)
    }

    pub fn presets(&self) -> Result<Vec<String>, Error> {
        let entries = match fs::read_dir(self.0.join("presets")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            other => other?,
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && let Some(file) = entry.file_name().to_str()
                && let Some(name) = file
                    .strip_prefix("meter-")
                    .and_then(|n| n.strip_suffix(".toml"))
                && self.preset(name).is_ok()
            {
                names.push(name.to_owned());
            }
        }
        names.sort();
        Ok(names)
    }
}

fn read(path: &Path) -> Result<Settings, Error> {
    let mut text = String::new();
    fs::File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_string(&mut text)?;
    if text.len() as u64 > MAX_BYTES {
        return Err(Error::Invalid("configuration too large"));
    }
    parse(&text)
}

fn parse(text: &str) -> Result<Settings, Error> {
    let mut settings: Settings = toml::from_str(text)?;
    // Older versions wrote toolbar_pinned=true even without user interaction.
    if settings.toolbar_pinned
        && text.contains("toolbar_pinned")
        && toml::from_str::<toml::Table>(text)?.contains_key("toolbar_pinned")
    {
        settings.toolbar_pinned = false;
    }
    settings.validate().map_err(Error::Invalid)?;
    Ok(settings)
}

fn write(path: &Path, settings: &Settings) -> Result<(), Error> {
    settings.validate().map_err(Error::Invalid)?;
    let text = toml::to_string_pretty(settings)?;
    let parent = path
        .parent()
        .ok_or(Error::Invalid("missing parent directory"))?;
    fs::create_dir_all(parent)?;
    let mut pending = tempfile::NamedTempFile::new_in(parent)?;
    pending.write_all(text.as_bytes())?;
    pending.as_file().sync_all()?;
    pending.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_and_replace_is_validated() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let mut s = store.load().unwrap();
        assert_eq!(s, Settings::default());
        assert_eq!(
            s,
            parse(include_str!("../../../config/presets/default.toml")).unwrap()
        );
        store.save(&s).unwrap();
        s.fps = 120;
        s.vsync = false;
        store.save(&s).unwrap();
        assert_eq!(s, store.load().unwrap());
        // Files written before the field existed still default to vsync on.
        assert!(parse("fps = 60").unwrap().vsync);
        s.view.gain_db = f32::NAN;
        assert!(store.save(&s).is_err());
        assert_eq!(store.load().unwrap().fps, 120);
        assert!(parse("version = 2").is_err());
        assert!(parse("fps = 0").is_err());
    }

    #[test]
    fn presets_stay_inside_profile() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        for name in ["", ".", "..", "../outside", "C:/evil", " bad", "a\\b"] {
            assert!(store.save_preset(name, &Settings::default()).is_err());
        }
        store.save_preset("Mix A", &Settings::default()).unwrap();
        assert_eq!(store.presets().unwrap(), ["Mix A"]);
        assert_eq!(store.load_preset("Mix A").unwrap(), Settings::default());
    }
}

#[test]
fn language_defaults_to_english_and_round_trips() {
    assert_eq!(parse("").unwrap().language, crate::Language::En);
    let settings = Settings {
        language: crate::Language::Id,
        ..Default::default()
    };
    let text = toml::to_string(&settings).unwrap();
    assert!(text.contains("language = \"id\""));
    assert_eq!(parse(&text).unwrap().language, crate::Language::Id);
}

#[test]
fn old_toolbar_default_migrates_and_explicit_pin_persists() {
    assert!(!parse("toolbar_pinned = true").unwrap().toolbar_pinned);
    let mut settings = Settings::default();
    assert!(!settings.toolbar_pinned);
    settings.toolbar_pinned = true;
    assert!(
        parse(&toml::to_string(&settings).unwrap())
            .unwrap()
            .toolbar_pinned
    );
}
