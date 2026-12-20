//! The two signed lists an app reads.
//!
//! - `keys.json`: signed by a root key. Which release keys are valid, and for which apps.
//! - `<channel>.json`: signed by a release key (or a root key). One version of one app on one channel: every file it
//!   is made of, with sizes, SHA-256 sums, where to download it whole (zstd-compressed) and patches from earlier copies.
//!
//! Both carry a sequence number that only goes up and an expiry time. Download addresses are relative to the folder
//! the list came from, so the files can move to other storage without signing anything again.

use crate::keys::{public_key, Envelope};
use crate::{is_sha256, version, Error, Result};
use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const KEYS_KIND: &str = "neonconnect-keys";
pub const RELEASE_KIND: &str = "neonconnect-release";
/// The largest single file a release may hold.
pub const MAX_FILE: u64 = 2 << 30;
/// How far an app's clock may be behind before a list counts as expired.
pub const CLOCK_SLACK: u64 = 86_400;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeyList {
    pub kind: String,
    pub v: u32,
    pub seq: u64,
    pub expires: u64,
    pub keys: Vec<KeyEntry>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeyEntry {
    /// The release key's public half (bare 32 bytes, base64).
    pub public: String,
    /// The apps it may sign for; `*` for all.
    pub apps: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseList {
    pub kind: String,
    pub v: u32,
    pub app: String,
    pub channel: String,
    pub seq: u64,
    pub issued: u64,
    pub expires: u64,
    pub version: String,
    #[serde(default)]
    pub notes: String,
    /// A fix that should be installed at the next quiet moment rather than waiting for the app's usual time.
    #[serde(default)]
    pub urgent: bool,
    /// Versions pulled back: installs on them go back to their last good version.
    #[serde(default)]
    pub withdrawn: Vec<String>,
    pub platforms: BTreeMap<String, Platform>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Platform {
    /// The file the starter opens, one of `files`.
    pub entry: String,
    /// The starter itself, placed in the install folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starter: Option<FileEntry>,
    pub files: Vec<FileEntry>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileEntry {
    /// Where the file goes inside the version's folder, with `/` between folders.
    pub path: String,
    pub size: u64,
    pub sha256: String,
    /// Mark it runnable (Linux and macOS).
    #[serde(default)]
    pub exec: bool,
    /// The whole file, zstd-compressed.
    pub full: Blob,
    /// Patches that turn an earlier copy (named by its SHA-256) into this file.
    #[serde(default)]
    pub patches: Vec<Patch>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Blob {
    pub url: String,
    pub size: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Patch {
    pub from: String,
    pub url: String,
    pub size: u64,
}

fn refused(m: &str) -> Error {
    Error::Refused(m.to_string())
}

/// Checks a key list against the root keys. `min_seq` is the highest sequence number already seen (0 at first).
pub fn verify_keys(env: &Envelope, roots: &[VerifyingKey], now: u64, min_seq: u64) -> Result<KeyList> {
    if env.signer(roots).is_none() {
        return Err(refused("The key list is not signed by the publisher, so no update was installed."));
    }
    let list: KeyList = serde_json::from_str(&env.body).map_err(|_| refused("The key list is damaged."))?;
    if list.kind != KEYS_KIND || list.v != 1 {
        return Err(refused("The key list is damaged."));
    }
    if list.seq < min_seq {
        return Err(refused("The key list is older than one already seen, so it was refused."));
    }
    if now > list.expires + CLOCK_SLACK {
        return Err(refused("The key list has expired, so no update was installed."));
    }
    Ok(list)
}

impl KeyList {
    /// The release keys this list allows for `app`, plus the root keys (which may always sign).
    pub fn signers(&self, app: &str, roots: &[VerifyingKey]) -> Vec<VerifyingKey> {
        let mut out = roots.to_vec();
        for k in &self.keys {
            if k.apps.iter().any(|a| a == "*" || a == app) {
                if let Ok(key) = public_key(&k.public) {
                    out.push(key);
                }
            }
        }
        out
    }
}

/// Checks a release list: signed by one of `signers`, for this app and channel, not expired, not older than `min_seq`,
/// and sane in every field. Returns the list.
pub fn verify_release(env: &Envelope, signers: &[VerifyingKey], app: &str, channel: &str, now: u64, min_seq: u64) -> Result<ReleaseList> {
    if env.signer(signers).is_none() {
        return Err(refused("The update was not signed by the publisher, so it was not installed."));
    }
    let list: ReleaseList = serde_json::from_str(&env.body).map_err(|_| refused("The update information is damaged."))?;
    if list.kind != RELEASE_KIND || list.v != 1 {
        return Err(refused("The update information is damaged."));
    }
    if list.app != app || list.channel != channel {
        return Err(refused("The update information is for a different app or channel, so it was refused."));
    }
    if list.seq < min_seq {
        return Err(refused("The update information is older than what was already seen, so it was refused."));
    }
    if now > list.expires + CLOCK_SLACK {
        return Err(refused("The update information has expired, so no update was installed."));
    }
    list.check()?;
    Ok(list)
}

impl ReleaseList {
    /// Every field an app relies on is well formed. Called by `verify_release` and by the release tool before signing.
    pub fn check(&self) -> Result<()> {
        if !version::folder_safe(&self.version) || version::parse(&self.version).is_none() {
            return Err(refused("The update's version number is not valid."));
        }
        for (name, p) in &self.platforms {
            if name.is_empty() || name.len() > 40 {
                return Err(refused("The update information is damaged."));
            }
            let mut seen = std::collections::HashSet::new();
            for f in &p.files {
                f.check()?;
                if !seen.insert(f.path.to_ascii_lowercase()) {
                    return Err(refused("The update lists the same file twice."));
                }
            }
            if !p.files.iter().any(|f| f.path == p.entry) {
                return Err(refused("The update does not include the program to open."));
            }
            if let Some(s) = &p.starter {
                s.check()?;
                if s.path.contains('/') {
                    return Err(refused("The update information is damaged."));
                }
            }
        }
        Ok(())
    }
    /// The files for this computer.
    pub fn for_platform(&self, platform: &str) -> Option<&Platform> {
        self.platforms.get(platform)
    }
}

/// Is this a safe relative path: folders and a name made of ordinary characters, no `..`, no drive or root?
pub fn safe_path(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 260
        && !p.starts_with('/')
        && p.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && !part.ends_with('.')
                && part.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ' | '+' | '(' | ')'))
        })
}

fn safe_url(u: &str) -> bool {
    !u.is_empty()
        && u.len() <= 2000
        && (u.starts_with("https://") || (!u.contains("://") && !u.starts_with('/') && !u.split('/').any(|p| p == "..")))
        && !u.chars().any(|c| c.is_whitespace() || c == '\\')
}

impl FileEntry {
    fn check(&self) -> Result<()> {
        let ok = safe_path(&self.path)
            && is_sha256(&self.sha256)
            && self.size <= MAX_FILE
            && safe_url(&self.full.url)
            && self.full.size > 0
            && self.full.size <= MAX_FILE + (1 << 20)
            && self.patches.iter().all(|p| is_sha256(&p.from) && safe_url(&p.url) && p.size > 0 && p.size <= MAX_FILE);
        if ok {
            Ok(())
        } else {
            Err(refused("The update information names a file it should not."))
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use ed25519_dalek::{Signer, SigningKey};

    pub fn sign(k: &SigningKey, body: &str) -> Envelope {
        Envelope { body: body.into(), sig: STANDARD.encode(k.sign(body.as_bytes()).to_bytes()), key: String::new() }
    }
    pub fn file(path: &str) -> FileEntry {
        FileEntry { path: path.into(), size: 5, sha256: "a".repeat(64), exec: true, full: Blob { url: format!("blobs/{}.zst", "a".repeat(64)), size: 9 }, patches: vec![] }
    }
    pub fn release(version: &str, seq: u64) -> ReleaseList {
        let mut platforms = BTreeMap::new();
        platforms.insert("linux-x86_64".into(), Platform { entry: "app".into(), starter: None, files: vec![file("app")] });
        ReleaseList { kind: RELEASE_KIND.into(), v: 1, app: "demo".into(), channel: "stable".into(), seq, issued: 100, expires: 1000, version: version.into(), notes: String::new(), urgent: false, withdrawn: vec![], platforms }
    }

    #[test]
    fn a_good_list_passes_and_a_bad_one_does_not() {
        let k = SigningKey::from_bytes(&[1; 32]);
        let other = SigningKey::from_bytes(&[2; 32]);
        let env = sign(&k, &serde_json::to_string(&release("1.0.0", 5)).unwrap());
        let keys = [k.verifying_key()];
        assert_eq!(verify_release(&env, &keys, "demo", "stable", 500, 5).unwrap().version, "1.0.0");
        assert!(verify_release(&env, &[other.verifying_key()], "demo", "stable", 500, 0).is_err(), "someone else's key");
        assert!(verify_release(&env, &keys, "other", "stable", 500, 0).is_err(), "another app");
        assert!(verify_release(&env, &keys, "demo", "beta", 500, 0).is_err(), "another channel");
        assert!(verify_release(&env, &keys, "demo", "stable", 500, 6).is_err(), "replayed old list");
        assert!(verify_release(&env, &keys, "demo", "stable", 1000 + CLOCK_SLACK + 1, 0).is_err(), "expired");
        assert!(verify_release(&env, &keys, "demo", "stable", 1000 + CLOCK_SLACK, 0).is_ok(), "slack for a slow clock");
    }
    #[test]
    fn a_list_that_names_bad_files_is_refused_even_when_signed() {
        let k = SigningKey::from_bytes(&[1; 32]);
        for bad in ["../evil", "/etc/passwd", "a/../../b", "C:\\x", "con.", ""] {
            let mut r = release("1.0.0", 1);
            let p = r.platforms.get_mut("linux-x86_64").unwrap();
            p.files.push(file(bad));
            let env = sign(&k, &serde_json::to_string(&r).unwrap());
            assert!(verify_release(&env, &[k.verifying_key()], "demo", "stable", 500, 0).is_err(), "{bad}");
        }
        let mut r = release("1.0.0", 1);
        r.platforms.get_mut("linux-x86_64").unwrap().files[0].full.url = "file:///etc/passwd".into();
        assert!(r.check().is_err());
        let mut r = release("1.0.0", 1);
        r.platforms.get_mut("linux-x86_64").unwrap().entry = "missing".into();
        assert!(r.check().is_err());
        let mut r = release("../1", 1);
        r.version = "../1".into();
        assert!(r.check().is_err());
    }
    #[test]
    fn key_lists_hand_out_release_keys_per_app() {
        let root = SigningKey::from_bytes(&[9; 32]);
        let rel = SigningKey::from_bytes(&[8; 32]);
        let list = KeyList { kind: KEYS_KIND.into(), v: 1, seq: 3, expires: 1000, keys: vec![KeyEntry { public: STANDARD.encode(rel.verifying_key().as_bytes()), apps: vec!["demo".into()], note: String::new() }] };
        let env = sign(&root, &serde_json::to_string(&list).unwrap());
        let roots = [root.verifying_key()];
        let got = verify_keys(&env, &roots, 10, 3).unwrap();
        assert!(got.signers("demo", &roots).contains(&rel.verifying_key()));
        assert!(!got.signers("other", &roots).contains(&rel.verifying_key()));
        assert!(verify_keys(&env, &roots, 10, 4).is_err(), "older key list");
        assert!(verify_keys(&env, &[rel.verifying_key()], 10, 0).is_err(), "a release key can't sign the key list");
    }
}
