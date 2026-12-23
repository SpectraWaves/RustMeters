use crate::Channel;
use std::time::Duration;

// Update source of truth: GitHub Releases of the upstream repo (design Q2).
// The stable channel resolves through GitHub's latest-release redirect, so
// no API quota is spent on the common path.
const REPO: &str = "SpectraWaves/minimeters-craft";
const MANIFEST_NAME: &str = "latest.json";
const BETA_MANIFEST_NAME: &str = "latest-beta.json";

fn net_err<E: std::fmt::Display>(e: E) -> crate::Error {
    crate::Error::Network(e.to_string())
}

pub fn client() -> Result<reqwest::blocking::Client, crate::Error> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .user_agent("minimeters-craft-updater")
        .build()
        .map_err(net_err)
}

fn stable_manifest_url() -> String {
    format!("https://github.com/{REPO}/releases/latest/download/{MANIFEST_NAME}")
}

fn stable_signature_url() -> String {
    format!("{}.minisig", stable_manifest_url())
}

fn releases_api_url() -> String {
    format!("https://api.github.com/repos/{REPO}/releases?per_page=20")
}

// First prerelease in the listing that carries both beta manifest assets.
// Malformed entries are skipped, never fatal: the listing is untrusted input.
fn beta_asset_urls(listing_json: &str) -> Option<(String, String)> {
    let listing: serde_json::Value = serde_json::from_str(listing_json).ok()?;
    for release in listing.as_array()? {
        if release.get("prerelease").and_then(|v| v.as_bool()) != Some(true) {
            continue;
        }
        let Some(assets) = release.get("assets").and_then(|v| v.as_array()) else {
            continue;
        };
        let mut found = |name: &str| {
            assets.iter().find_map(|a| {
                (a.get("name").and_then(|n| n.as_str()) == Some(name))
                    .then(|| a.get("browser_download_url").and_then(|u| u.as_str()))
                    .flatten()
            })
        };
        if let (Some(m), Some(s)) = (
            found(BETA_MANIFEST_NAME),
            found(&format!("{BETA_MANIFEST_NAME}.minisig")),
        ) {
            return Some((m.to_string(), s.to_string()));
        }
    }
    None
}

fn get_text(client: &reqwest::blocking::Client, url: &str) -> Result<String, crate::Error> {
    let response = client.get(url).send().map_err(net_err)?;
    if !response.status().is_success() {
        return Err(crate::Error::Network(format!(
            "GET {url} returned {}",
            response.status()
        )));
    }
    response.text().map_err(net_err)
}

/// Fetches and signature-verifies the manifest for `channel`.
/// Returns the raw manifest bytes (already trusted) for parsing.
pub fn fetch_verified_manifest(
    client: &reqwest::blocking::Client,
    channel: Channel,
) -> Result<Vec<u8>, crate::Error> {
    let (manifest_url, signature_url) = match channel {
        Channel::Stable => (stable_manifest_url(), stable_signature_url()),
        Channel::Prerelease => {
            let listing = get_text(client, &releases_api_url())?;
            beta_asset_urls(&listing)
                .ok_or_else(|| crate::Error::Network("no prerelease manifest found".into()))?
        }
    };
    let manifest_text = get_text(client, &manifest_url)?;
    let signature_text = get_text(client, &signature_url)?;
    crate::verify::verify_manifest_signature(manifest_text.as_bytes(), &signature_text)?;
    Ok(manifest_text.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = r#"[
        { "prerelease": false, "assets": [
            { "name": "latest.json", "browser_download_url": "https://example.invalid/latest.json" },
            { "name": "latest.json.minisig", "browser_download_url": "https://example.invalid/latest.json.minisig" }
        ]},
        { "prerelease": true, "assets": [
            { "name": "latest-beta.json", "browser_download_url": "https://example.invalid/beta/latest-beta.json" },
            { "name": "latest-beta.json.minisig", "browser_download_url": "https://example.invalid/beta/latest-beta.json.minisig" }
        ]}
    ]"#;

    #[test]
    fn beta_urls_pick_first_complete_prerelease() {
        let (m, s) = beta_asset_urls(LISTING).unwrap();
        assert_eq!(m, "https://example.invalid/beta/latest-beta.json");
        assert_eq!(s, "https://example.invalid/beta/latest-beta.json.minisig");
    }

    #[test]
    fn beta_urls_none_on_garbage_or_stable_only() {
        assert!(beta_asset_urls("garbage").is_none());
        let stable_only = r#"[{"prerelease": false, "assets": []}]"#;
        assert!(beta_asset_urls(stable_only).is_none());
    }

    #[test]
    fn stable_urls_point_at_latest_release() {
        assert_eq!(
            stable_manifest_url(),
            "https://github.com/SpectraWaves/minimeters-craft/releases/latest/download/latest.json"
        );
        assert!(stable_signature_url().ends_with("latest.json.minisig"));
    }
}
