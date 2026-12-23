use sha2::{Digest, Sha256};
use std::io::Cursor;

// Production manifest-signing public key (see docs/operations/signing-keys.md).
// Rotation embeds both keys for one bridge release; never edit this in place.
pub const PUBLIC_KEY_BASE64: &str = "RWSEvAmCRpx9kaHFdekwJZQkYEYfs691S6eq78OSAX2Zpxsr5evM03+7";

pub fn verify_manifest_signature(
    manifest_bytes: &[u8],
    signature_box_text: &str,
) -> Result<(), crate::Error> {
    verify_with_key(PUBLIC_KEY_BASE64, manifest_bytes, signature_box_text)
}

fn verify_with_key(
    pk_base64: &str,
    data: &[u8],
    signature_box_text: &str,
) -> Result<(), crate::Error> {
    let pk = minisign::PublicKey::from_base64(pk_base64)
        .map_err(|e| crate::Error::Signature(format!("bad embedded public key: {e}")))?;
    let sig_box = minisign::SignatureBox::from_string(signature_box_text)
        .map_err(|e| crate::Error::Signature(format!("bad signature box: {e}")))?;
    minisign::verify(&pk, &sig_box, Cursor::new(data), true, false, false)
        .map_err(|e| crate::Error::Signature(e.to_string()))
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

pub fn sha256_file(path: &std::path::Path) -> Result<String, crate::Error> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_keypair() -> (minisign::KeyPair, String) {
        let kp = minisign::KeyPair::generate_unencrypted_keypair(
            minisign::KeyAlgorithm::Ed25519,
        )
        .unwrap();
        let pk = kp.pk.to_base64();
        (kp, pk)
    }

    fn sign(kp: &minisign::KeyPair, data: &[u8]) -> String {
        minisign::sign(Some(&kp.pk), &kp.sk, Cursor::new(data), None, None)
            .unwrap()
            .into_string()
    }

    #[test]
    fn valid_signature_verifies() {
        let (kp, pk) = test_keypair();
        let data = b"{\"version\":\"0.2.0\"}";
        let sig = sign(&kp, data);
        verify_with_key(&pk, data, &sig).unwrap();
    }

    #[test]
    fn tampered_data_fails() {
        let (kp, pk) = test_keypair();
        let sig = sign(&kp, b"original");
        assert!(verify_with_key(&pk, b"tampered", &sig).is_err());
    }

    #[test]
    fn wrong_key_fails() {
        let (kp, _) = test_keypair();
        let (_, other_pk) = test_keypair();
        let sig = sign(&kp, b"data");
        assert!(verify_with_key(&other_pk, b"data", &sig).is_err());
    }

    #[test]
    fn garbage_signature_fails() {
        let (_, pk) = test_keypair();
        assert!(verify_with_key(&pk, b"data", "not a signature box").is_err());
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn production_key_parses() {
        minisign::PublicKey::from_base64(PUBLIC_KEY_BASE64).unwrap();
    }
}
