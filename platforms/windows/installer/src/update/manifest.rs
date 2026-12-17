//! Treat every byte from the release feed and cache as untrusted. Only the
//! pinned Ed25519 key can authorize an exact Windows installer.
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io;

pub(super) const SETUP: &str = "TypePilot-win-Setup.exe";
pub(super) const MANIFEST: &str = "TypePilot-win-Update.json";
const KEY: &str = include_str!("public-key.txt");
const MAX_LIFETIME: u64 = 180 * 86400;
const MAX_SIZE: u64 = 64 * 1024 * 1024;

pub(super) fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "更新文件未通过验证，已保留当前版本。请稍后重试。",
    )
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Version([u16; 3]);

impl Version {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let mut fields = [0; 3];
        for field in &mut fields {
            let s = parts.next()?;
            if s.len() > 5
                || s.len() > 1 && s.starts_with('0')
                || !s.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            *field = s.parse().ok()?;
        }
        parts.next().is_none().then_some(Self(fields))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a}.{b}.{c}")
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
}

pub(super) fn latest(json: &[u8]) -> io::Result<Option<Version>> {
    let releases: Vec<Release> = serde_json::from_slice(json).map_err(|_| invalid())?;
    // Windows community previews intentionally share the repository with stable macOS releases.
    Ok(releases
        .iter()
        .filter(|r| !r.draft)
        .filter_map(|r| Version::parse(r.tag_name.strip_prefix("windows-v")?))
        .max())
}

fn decode<const N: usize>(text: &str) -> io::Result<[u8; N]> {
    if text.len() != 2 * N || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    let mut result = [0; N];
    for (index, byte) in result.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * index..2 * index + 2], 16).map_err(|_| invalid())?;
    }
    Ok(result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    signed: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signed {
    product: String,
    platform: String,
    channel: String,
    version: String,
    filename: String,
    size: u64,
    sha256: String,
    issued: u64,
    expires: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Update {
    pub version: Version,
    pub size: usize,
    pub expires: u64,
    hash: [u8; 32],
}

impl Update {
    pub fn verified(bytes: &[u8], expected: Version, now: u64) -> io::Result<Self> {
        let key = VerifyingKey::from_bytes(&decode(KEY.trim())?).map_err(|_| invalid())?;
        Self::verify(bytes, &key, expected, now)
    }

    fn verify(bytes: &[u8], key: &VerifyingKey, expected: Version, now: u64) -> io::Result<Self> {
        let envelope: Envelope = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        let sig = Signature::from_bytes(&decode(&envelope.signature)?);
        key.verify_strict(envelope.signed.as_bytes(), &sig)
            .map_err(|_| invalid())?;
        let s: Signed = serde_json::from_str(&envelope.signed).map_err(|_| invalid())?;
        if s.product != "TypePilot"
            || s.platform != "windows-x64"
            || s.channel != "community"
            || s.filename != SETUP
            || s.version != expected.to_string()
            || !(4096..=MAX_SIZE).contains(&s.size)
            || s.expires <= s.issued
            || s.expires - s.issued > MAX_LIFETIME
            || s.issued > now.saturating_add(300)
            || s.expires <= now
        {
            return Err(invalid());
        }
        Ok(Self {
            version: expected,
            size: s.size as usize,
            expires: s.expires,
            hash: decode(&s.sha256)?,
        })
    }

    pub fn check_payload(&self, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() != self.size
            || !bytes.starts_with(b"MZ")
            || Sha256::digest(bytes)[..] != self.hash
        {
            return Err(invalid());
        }
        Ok(())
    }

    pub fn checkpoint(&self, old: Option<&str>) -> io::Result<String> {
        let hash = format!("{:x}", sha2::digest::Output::<Sha256>::from(self.hash));
        if let Some(s) = old {
            let (version, previous) = s.split_once(' ').ok_or_else(invalid)?;
            let version = Version::parse(version).ok_or_else(invalid)?;
            if self.version < version || (self.version == version && previous != hash) {
                return Err(invalid());
            }
        }
        Ok(format!("{} {hash}", self.version))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::json;

    const V: Version = Version([0, 2, 10]);

    #[test]
    fn only_numeric_windows_tags_can_select_the_installer() {
        let feed = json!([
            {"tag_name":"v22.2.1","draft":false},
            {"tag_name":"windows-v9.1.9","draft":true},
            {"tag_name":"windows-v0.2.10","draft":false,"prerelease":true},
            {"tag_name":"windows-v0.2.9","draft":false,"assets":[{"url":"ignored"}]},
            {"tag_name":"windows-v1.0.0/elsewhere","draft":false}
        ]);
        assert_eq!(latest(feed.to_string().as_bytes()).unwrap(), Some(V));
        assert_eq!(latest(b"[]").unwrap(), None);
        assert!(latest(b"{}").is_err());
        for s in [
            "1",
            "1.0",
            "1.0.0-rc",
            "1.0.+1",
            "65536.0.0",
            "1.0.00",
            "1..0",
            "1.0.0.1",
        ] {
            assert_eq!(Version::parse(s), None);
        }
        assert!(Version::parse("0.3.0").unwrap() > V);
    }

    #[test]
    fn signatures_bind_product_target_time_and_every_byte_of_the_installer() {
        let fixture = SigningKey::from_bytes(&[7; 32]);
        let key = fixture.verifying_key();
        let mut exe = vec![0; 8192];
        exe[..2].copy_from_slice(b"MZ");
        let signed = json!({
            "product":"TypePilot","platform":"windows-x64","channel":"community",
            "version":"0.2.10","filename":SETUP,"size":exe.len(),
            "sha256":format!("{:x}",Sha256::digest(&exe)),"issued":2000,"expires":5000
        });
        let envelope = |doc: serde_json::Value| {
            let raw = doc.to_string();
            let signature = fixture
                .sign(raw.as_bytes())
                .to_bytes()
                .iter()
                .map(|v| format!("{v:02x}"))
                .collect::<String>();
            json!({"signed":raw,"signature":signature})
                .to_string()
                .into_bytes()
        };
        let bytes = envelope(signed.clone());
        let verified = Update::verify(&bytes, &key, V, 3000).unwrap();
        assert!(Update::verified(&bytes, V, 3000).is_err());
        assert!(Update::verify(&bytes, &key, V, 5000).is_err());
        assert!(Update::verify(&bytes, &key, V, 1000).is_err());
        assert!(Update::verify(&bytes, &key, Version([0, 2, 11]), 3000).is_err());
        for (field, value) in [
            ("filename", json!("outside.exe")),
            ("product", json!("Test")),
            ("platform", json!("windows-arm64")),
            ("channel", json!("development")),
            ("size", json!(MAX_SIZE + 1)),
            ("sha256", json!("+a".repeat(32))),
            ("expires", json!(MAX_LIFETIME + 2001)),
            ("args", json!("--uninstall")),
        ] {
            let mut bad = signed.clone();
            bad[field] = value;
            assert!(
                Update::verify(&envelope(bad), &key, V, 3000).is_err(),
                "{field}"
            );
        }
        let mut bad = bytes;
        let index = bad.windows(9).position(|s| s == b"TypePilot").unwrap();
        bad[index] = b't';
        assert!(Update::verify(&bad, &key, V, 3000).is_err());
        verified.check_payload(&exe).unwrap();
        assert!(verified.check_payload(&exe[..4000]).is_err());
        exe[7000] = 1;
        assert!(verified.check_payload(&exe).is_err());
        let saved = verified.checkpoint(None).unwrap();
        assert_eq!(verified.checkpoint(Some(&saved)).unwrap(), saved);
        assert!(verified.checkpoint(Some("0.2.11 ignored")).is_err());
        assert!(verified.checkpoint(Some("0.2.10 changed")).is_err());
    }
}
