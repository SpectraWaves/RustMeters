use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetKind {
    InnoSetup,
    PortableZip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Prerelease,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestAsset {
    pub kind: AssetKind,
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u32,
    pub version: String,
    pub channel: Channel,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub mandatory: bool,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub notes_url: String,
    pub assets: Vec<ManifestAsset>,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, crate::Error> {
        let manifest: Self = serde_json::from_str(text)
            .map_err(|e| crate::Error::Manifest(e.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), crate::Error> {
        if self.schema_version != 1 {
            return Err(crate::Error::Manifest(format!(
                "unsupported schema_version {}",
                self.schema_version
            )));
        }
        if self.semver().is_none() {
            return Err(crate::Error::Manifest(format!(
                "invalid version {:?}",
                self.version
            )));
        }
        if self.assets.is_empty() {
            return Err(crate::Error::Manifest("manifest has no assets".into()));
        }
        for asset in &self.assets {
            if asset.name.is_empty() || asset.url.is_empty() || asset.sha256.len() != 64 {
                return Err(crate::Error::Manifest(format!(
                    "invalid asset {}",
                    asset.name
                )));
            }
            if !asset.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(crate::Error::Manifest(format!(
                    "asset {} has a non-hex sha256",
                    asset.name
                )));
            }
        }
        Ok(())
    }

    pub fn semver(&self) -> Option<semver::Version> {
        semver::Version::parse(&self.version).ok()
    }

    pub fn asset_for(&self, kind: AssetKind) -> Option<&ManifestAsset> {
        self.assets.iter().find(|a| a.kind == kind)
    }

    // A skipped version only suppresses offers up to and including itself;
    // anything newer is offered again.
    pub fn should_offer(&self, current: &str, skipped: Option<&str>) -> bool {
        let (Some(new), Ok(cur)) = (self.semver(), semver::Version::parse(current)) else {
            return false;
        };
        if new <= cur {
            return false;
        }
        if let Some(skipped) = skipped
            && let Ok(skipped) = semver::Version::parse(skipped)
            && new <= skipped
        {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
        "schema_version": 1,
        "version": "0.2.0",
        "channel": "stable",
        "published_at": "2026-12-23T00:00:00Z",
        "mandatory": false,
        "notes": "New meters.",
        "notes_url": "https://example.invalid/releases/v0.2.0",
        "assets": [
            { "kind": "inno-setup", "name": "MiniMetersCraft-0.2.0-setup.exe",
              "url": "https://example.invalid/MiniMetersCraft-0.2.0-setup.exe",
              "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
              "size": 42 },
            { "kind": "portable-zip", "name": "app.zip",
              "url": "https://example.invalid/app.zip",
              "sha256": "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
              "size": 7 }
        ]
    }"#;

    fn fixture(version: &str) -> Manifest {
        Manifest::parse(&FIXTURE.replace("\"0.2.0\"", &format!("\"{version}\""))).unwrap()
    }

    #[test]
    fn fixture_parses_and_round_trips() {
        let m = Manifest::parse(FIXTURE).unwrap();
        assert_eq!(m.version, "0.2.0");
        assert_eq!(m.channel, Channel::Stable);
        assert_eq!(m.asset_for(AssetKind::InnoSetup).unwrap().size, 42);
        let text = serde_json::to_string(&m).unwrap();
        assert_eq!(Manifest::parse(&text).unwrap(), m);
    }

    #[test]
    fn offer_matrix() {
        assert!(fixture("0.2.0").should_offer("0.1.0", None));
        assert!(!fixture("0.1.0").should_offer("0.1.0", None));
        assert!(!fixture("0.1.0").should_offer("0.2.0", None));
        assert!(!fixture("0.2.0").should_offer("0.1.0", Some("0.2.0")));
        assert!(fixture("0.3.0").should_offer("0.1.0", Some("0.2.0")));
        assert!(fixture("0.2.0").should_offer("0.1.0", Some("garbage")));
        assert!(!fixture("0.2.0").should_offer("garbage", None));
    }

    #[test]
    fn invalid_manifests_are_rejected() {
        assert!(Manifest::parse("{}").is_err());
        assert!(Manifest::parse("not json").is_err());
        let mut m = fixture("0.2.0");
        m.schema_version = 2;
        assert!(m.validate().is_err());
        let mut m = fixture("0.2.0");
        m.version = "not-a-version".into();
        assert!(m.validate().is_err());
        let mut m = fixture("0.2.0");
        m.assets.clear();
        assert!(m.validate().is_err());
        let mut m = fixture("0.2.0");
        m.assets[0].sha256 = "xyz".into();
        assert!(m.validate().is_err());
    }

    #[test]
    fn prerelease_version_shapes_parse() {
        let m = fixture("0.2.0-beta.1");
        assert_eq!(m.semver().unwrap().pre.as_str(), "beta.1");
    }
}
