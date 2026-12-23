use crate::ManifestAsset;
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

fn net_err<E: std::fmt::Display>(e: E) -> crate::Error {
    crate::Error::Network(e.to_string())
}

/// Streams `asset` to `dest_dir` and verifies its SHA256 before returning.
/// `on_progress` receives (received, total); total falls back to bytes seen
/// when the server sends no length.
pub fn download_asset(
    client: &reqwest::blocking::Client,
    asset: &ManifestAsset,
    dest_dir: &Path,
    on_progress: &dyn Fn(u64, u64),
) -> Result<PathBuf, crate::Error> {
    if !asset.url.starts_with("https://") && !asset.url.starts_with("http://127.0.0.1") && !asset.url.starts_with("http://localhost") {
        return Err(crate::Error::Network(format!(
            "refusing non-https asset url {}",
            asset.url
        )));
    }
    std::fs::create_dir_all(dest_dir)?;
    let mut response = client.get(&asset.url).send().map_err(net_err)?;
    if !response.status().is_success() {
        return Err(crate::Error::Network(format!(
            "GET {} returned {}",
            asset.url,
            response.status()
        )));
    }
    let total = response.content_length().unwrap_or(asset.size);
    let dest = dest_dir.join(&asset.name);
    let tmp = dest.with_extension("part");
    let mut received: u64 = 0;
    let result = (|file: &mut File| -> Result<(), crate::Error> {
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = response.read(&mut buf).map_err(net_err)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            received += n as u64;
            on_progress(received, total);
        }
        file.sync_all()?;
        Ok(())
    })(&mut File::create(&tmp)?);
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    let actual = crate::verify::sha256_file(&tmp)?;
    if !actual.eq_ignore_ascii_case(&asset.sha256) {
        let _ = std::fs::remove_file(&tmp);
        return Err(crate::Error::Integrity(format!(
            "sha256 mismatch for {}: expected {}, got {actual}",
            asset.name, asset.sha256
        )));
    }
    std::fs::rename(&tmp, &dest)?;
    Ok(dest)
}

pub fn throttle_delay() -> Duration {
    Duration::from_millis(100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read as _, Write as _},
        net::TcpListener,
        thread,
    };

    fn serve_once(body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut req = [0u8; 1024];
            let _ = stream.read(&mut req);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        });
        format!("http://127.0.0.1:{port}/asset.bin")
    }

    fn asset(url: String, sha256: String, size: u64) -> ManifestAsset {
        ManifestAsset {
            kind: crate::AssetKind::PortableZip,
            name: "asset.bin".into(),
            url,
            sha256,
            size,
        }
    }

    #[test]
    fn download_writes_file_and_reports_progress() {
        let dir = tempfile::tempdir().unwrap();
        let body = b"hello update".to_vec();
        let url = serve_once(body.clone());
        let client = reqwest::blocking::Client::new();
        let progress = std::sync::Mutex::new(Vec::new());
        let dest = download_asset(
            &client,
            &asset(url, crate::verify::sha256_hex(&body), body.len() as u64),
            dir.path(),
            &|got, total| progress.lock().unwrap().push((got, total)),
        )
        .unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        let seen = progress.lock().unwrap();
        assert_eq!(seen.last().unwrap(), &(body.len() as u64, body.len() as u64));
    }

    #[test]
    fn sha_mismatch_deletes_partial_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        let url = serve_once(b"tampered".to_vec());
        let client = reqwest::blocking::Client::new();
        let err = download_asset(
            &client,
            &asset(url, crate::verify::sha256_hex(b"original"), 8),
            dir.path(),
            &|_, _| {},
        )
        .unwrap_err();
        assert!(matches!(err, crate::Error::Integrity(_)), "{err:?}");
        assert!(!dir.path().join("asset.part").exists());
        assert!(!dir.path().join("asset.bin").exists());
    }

    #[test]
    fn non_http_urls_are_refused_before_any_io() {
        let dir = tempfile::tempdir().unwrap();
        let client = reqwest::blocking::Client::new();
        let err = download_asset(
            &client,
            &asset("ftp://example.invalid/x".into(), "00".repeat(32), 1),
            dir.path(),
            &|_, _| {},
        )
        .unwrap_err();
        assert!(matches!(err, crate::Error::Network(_)), "{err:?}");
    }
}
