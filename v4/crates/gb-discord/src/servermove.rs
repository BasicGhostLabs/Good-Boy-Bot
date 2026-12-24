//! /server move: the code, and locking a server's data with it. The website only ever sees the code's fingerprint
//! (`id`), never the code, so what it holds can't be read there. The key comes from the code alone.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

/// The website the locked data is left at (the same one the hub uses).
pub fn site() -> String {
    std::env::var("GOODBOY_HUB_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "https://goodboyhub.pages.dev".into())
        .trim_end_matches('/')
        .to_string()
}
/// No 0/O or 1/I, so a code read out loud can't be typed wrong.
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const MAGIC: &[u8] = b"GBM1";
/// What is let in after unpacking (a server's data is far smaller).
const MOST: u64 = 200_000_000;

/// A new code: "GB-" and twelve letters and digits (60 random bits), in three groups.
pub fn new_code() -> Result<String, String> {
    let mut b = [0u8; 12];
    getrandom::getrandom(&mut b).map_err(|e| e.to_string())?;
    let s: String = b.iter().map(|x| ALPHABET[(*x as usize) % ALPHABET.len()] as char).collect();
    Ok(format!("GB-{}-{}-{}", &s[0..4], &s[4..8], &s[8..12]))
}
/// The code as typed, tidied: capitals, no spaces or dashes, no "GB" in front. None when it can't be a code.
pub fn tidy(code: &str) -> Option<String> {
    let s: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase();
    let s = if s.len() == 14 { s.strip_prefix("GB")?.to_string() } else { s };
    (s.len() == 12 && s.bytes().all(|b| ALPHABET.contains(&b))).then_some(s)
}
fn hash(what: &str, code: &str) -> [u8; 32] {
    Sha256::digest(format!("goodboy-move-{what}:{code}").as_bytes()).into()
}
/// What the new bot sends the website once the data is saved: only someone with the code can make it.
pub fn proof(code: &str) -> String {
    hash("done", code).iter().map(|b| format!("{b:02x}")).collect()
}
/// What the old bot leaves with the data, so the website can check the new bot's proof without knowing the code.
pub fn proof_check(code: &str) -> String {
    Sha256::digest(proof(code).as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}
/// What the website files the data under.
pub fn id(code: &str) -> String {
    hash("id", code).iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// Packs and locks a server's data.
pub fn lock(code: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(data).map_err(|e| e.to_string())?;
    let packed = z.finish().map_err(|e| e.to_string())?;
    let mut nonce = [0u8; 12];
    getrandom::getrandom(&mut nonce).map_err(|e| e.to_string())?;
    let sealed = ChaCha20Poly1305::new(Key::from_slice(&hash("key", code)))
        .encrypt(Nonce::from_slice(&nonce), packed.as_slice())
        .map_err(|_| "Could not lock the data.".to_string())?;
    Ok([MAGIC, &nonce, &sealed].concat())
}
/// Unlocks and unpacks it.
pub fn unlock(code: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "That data could not be opened with this code.".to_string();
    if bytes.len() < MAGIC.len() + 12 + 16 || &bytes[..4] != MAGIC {
        return Err(bad());
    }
    let packed = ChaCha20Poly1305::new(Key::from_slice(&hash("key", code)))
        .decrypt(Nonce::from_slice(&bytes[4..16]), &bytes[16..])
        .map_err(|_| bad())?;
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(packed.as_slice()).take(MOST).read_to_end(&mut out).map_err(|_| bad())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_code_locks_the_data_and_only_that_code_opens_it() {
        let code = new_code().unwrap();
        assert!(code.starts_with("GB-") && code.len() == 17, "{code}");
        let t = tidy(&code).unwrap();
        assert_eq!(
            tidy(&format!(" {} ", code.to_lowercase().replace('-', " "))),
            Some(t.clone()),
            "typed loosely still works"
        );
        assert_eq!(tidy("GB-1234"), None);
        let data = br#"{"goodboy_move":1,"guild":"1","tables":{}}"#.repeat(50);
        let locked = lock(&t, &data).unwrap();
        assert!(locked.len() < data.len(), "packed small");
        assert_eq!(unlock(&t, &locked).unwrap(), data);
        let other = tidy(&new_code().unwrap()).unwrap();
        assert!(unlock(&other, &locked).is_err());
        assert_ne!(id(&t), id(&other));
        assert_eq!(id(&t).len(), 32);
        assert!(!id(&t).contains(&t.to_lowercase()), "the website never sees the code");
        assert_eq!(proof_check(&t).len(), 64);
        assert_ne!(proof(&t), proof_check(&t), "the website can check the proof but not make it");
    }
}
