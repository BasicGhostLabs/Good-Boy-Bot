//! Keys and signatures.
//!
//! Every signed file is an envelope: `{"body": "<the JSON text that was signed>", "sig": "<base64 Ed25519>", "key": "<key id>"}`.
//! The body is kept as the exact text that was signed, so nothing is lost or reordered between signing and checking.
//!
//! Two kinds of key:
//! - a **root key** is built into the app and kept offline by the publisher. It signs only the key list.
//! - a **release key** signs release lists. The key list (signed by a root key) says which release keys are valid
//!   and for which apps, so a release key can be replaced at any time without updating the app first.

use crate::{Error, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

/// The start of an Ed25519 public key in SPKI DER form (what `openssl` and Node write): 12 bytes, then the 32-byte key.
const SPKI_HEAD: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
/// The start of an Ed25519 private key in PKCS#8 DER form.
#[cfg(feature = "make")]
const PKCS8_HEAD: [u8; 16] = [0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20];

/// A public key, read from base64 (the bare 32 bytes or SPKI DER, with or without PEM lines) or 64 hex digits.
pub fn public_key(text: &str) -> Result<VerifyingKey> {
    let bad = || Error::Refused("That is not an Ed25519 public key.".into());
    let raw = decode_key_text(text).ok_or_else(bad)?;
    let bytes: [u8; 32] = match raw.len() {
        32 => raw.try_into().map_err(|_| bad())?,
        44 if raw[..12] == SPKI_HEAD => raw[12..].try_into().map_err(|_| bad())?,
        _ => return Err(bad()),
    };
    VerifyingKey::from_bytes(&bytes).map_err(|_| bad())
}

/// A list of public keys separated by commas, spaces or new lines (how `NEONCONNECT_ROOT_KEYS` is written).
pub fn public_keys(list: &str) -> Result<Vec<VerifyingKey>> {
    list.split([',', ' ', '\n', '\r', ';']).filter(|s| !s.trim().is_empty()).map(public_key).collect()
}

fn decode_key_text(text: &str) -> Option<Vec<u8>> {
    let body: String = text
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .collect::<String>()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if body.len() == 64 && body.bytes().all(|b| b.is_ascii_hexdigit()) {
        return (0..32).map(|i| u8::from_str_radix(&body[2 * i..2 * i + 2], 16).ok()).collect();
    }
    STANDARD.decode(body).ok()
}

/// A short name for a key: the first 8 bytes of the SHA-256 of its 32 bytes, in hex.
pub fn key_id(key: &VerifyingKey) -> String {
    crate::sha256_hex(key.as_bytes())[..16].to_string()
}

/// The bare 32-byte public key in base64, the form written into key lists.
pub fn public_text(key: &VerifyingKey) -> String {
    STANDARD.encode(key.as_bytes())
}

/// A signed file.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Envelope {
    pub body: String,
    pub sig: String,
    #[serde(default)]
    pub key: String,
}

impl Envelope {
    /// Reads an envelope from JSON text.
    pub fn parse(text: &[u8]) -> Result<Envelope> {
        serde_json::from_slice(text).map_err(|_| Error::Refused("The update information is damaged.".into()))
    }
    /// Is this envelope signed by `key`?
    pub fn signed_by(&self, key: &VerifyingKey) -> bool {
        let Ok(sig) = STANDARD.decode(self.sig.trim()) else { return false };
        let Ok(sig) = Signature::from_slice(&sig) else { return false };
        key.verify(self.body.as_bytes(), &sig).is_ok()
    }
    /// The first of `keys` that signed this envelope, if any.
    pub fn signer<'a>(&self, keys: &'a [VerifyingKey]) -> Option<&'a VerifyingKey> {
        keys.iter().find(|k| self.signed_by(k))
    }
}

/// A private key for signing (the release tool only).
#[cfg(feature = "make")]
pub struct SigningKey(pub ed25519_dalek::SigningKey);

#[cfg(feature = "make")]
impl SigningKey {
    /// A new random key.
    pub fn generate() -> SigningKey {
        SigningKey(ed25519_dalek::SigningKey::generate(&mut rand_core::OsRng))
    }
    /// Reads a private key: PEM or base64 PKCS#8, or the bare 32-byte seed in base64 or hex. The error never shows the key.
    pub fn parse(text: &str) -> Result<SigningKey> {
        let t = text.trim().trim_matches(['"', '\'']).replace("\\n", "\n");
        if t.contains("PUBLIC KEY") {
            return Err(Error::Refused("That is the PUBLIC half of the key. Use the private key file.".into()));
        }
        let raw = decode_key_text(&t).ok_or_else(|| Error::Refused("That is not a private key this tool can read.".into()))?;
        let seed: [u8; 32] = match raw.len() {
            32 => raw.try_into().unwrap_or([0; 32]),
            48 if raw[..16] == PKCS8_HEAD => raw[16..].try_into().unwrap_or([0; 32]),
            _ => return Err(Error::Refused(format!("That is not a private key this tool can read ({} bytes).", raw.len()))),
        };
        Ok(SigningKey(ed25519_dalek::SigningKey::from_bytes(&seed)))
    }
    /// The private key as PEM (PKCS#8), the same form Node and openssl use.
    pub fn to_pem(&self) -> String {
        let mut der = PKCS8_HEAD.to_vec();
        der.extend_from_slice(self.0.as_bytes());
        format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", STANDARD.encode(der))
    }
    pub fn public(&self) -> VerifyingKey {
        self.0.verifying_key()
    }
    /// Signs a body.
    pub fn sign(&self, body: &str) -> Envelope {
        use ed25519_dalek::Signer;
        Envelope { body: body.to_string(), sig: STANDARD.encode(self.0.sign(body.as_bytes()).to_bytes()), key: key_id(&self.public()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(seed: u8) -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
    }
    fn sign(k: &ed25519_dalek::SigningKey, body: &str) -> Envelope {
        use ed25519_dalek::Signer;
        Envelope { body: body.into(), sig: STANDARD.encode(k.sign(body.as_bytes()).to_bytes()), key: key_id(&k.verifying_key()) }
    }

    #[test]
    fn every_way_of_writing_a_public_key_reads() {
        let k = key(3).verifying_key();
        let raw = STANDARD.encode(k.as_bytes());
        let mut der = SPKI_HEAD.to_vec();
        der.extend_from_slice(k.as_bytes());
        let spki = STANDARD.encode(&der);
        let pem = format!("-----BEGIN PUBLIC KEY-----\n{spki}\n-----END PUBLIC KEY-----\n");
        let hex = crate::hex(k.as_bytes());
        for t in [raw.as_str(), spki.as_str(), pem.as_str(), hex.as_str()] {
            assert_eq!(public_key(t).unwrap(), k, "{t}");
        }
        assert_eq!(public_keys(&format!("{raw}, {spki}\n")).unwrap().len(), 2);
        assert!(public_key("hello").is_err());
    }
    #[test]
    fn the_studio_key_reads() {
        // the key Studio already trusts, so it can become the first release key
        assert!(public_key("MCowBQYDK2VwAyEApTrY9xyHyaA25bYEByJGHj8iY0SFtPotyz4L6cE1ekg=").is_ok());
    }
    #[test]
    fn only_the_right_key_and_body_pass() {
        let (a, b) = (key(1), key(2));
        let e = sign(&a, r#"{"x":1}"#);
        assert!(e.signed_by(&a.verifying_key()));
        assert!(!e.signed_by(&b.verifying_key()));
        let mut changed = e.clone();
        changed.body = r#"{"x":2}"#.into();
        assert!(!changed.signed_by(&a.verifying_key()));
        let keys = [b.verifying_key(), a.verifying_key()];
        assert_eq!(e.signer(&keys), Some(&keys[1]));
        let mut junk = e.clone();
        junk.sig = "not base64!".into();
        assert!(!junk.signed_by(&a.verifying_key()));
    }
}
