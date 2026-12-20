//! NeonConnect: signed, patching, self-healing updates.
//!
//! An installed app looks like this:
//!
//! ```text
//! <install folder>/
//!   <App>.exe              the starter: tiny, never changes on its own, every shortcut points at it
//!   neonconnect.json       the state: which version runs, which one is the last good one, the trial
//!   versions/1.4.0/        a version that has proven itself
//!   versions/1.5.0/        the newest one, on trial until it calls `mark_healthy`
//! ```
//!
//! The starter opens whichever version the state names. An update is unpacked beside the running version and
//! becomes current by changing one small file, so nothing is ever overwritten while it runs. A new version that
//! crashes or never reports healthy is replaced by the last good one by the starter, without the user doing anything.
//!
//! What may be installed is decided by signed release lists: a root key (kept offline) vouches for release keys,
//! a release key signs each list, and each list names every file's size and SHA-256. A list with a lower sequence
//! number than one already seen, or past its expiry, is refused, so nobody can replay an old list or freeze an app on
//! an old version.
//!
//! Copyright (c) 2026 Basic Ghost Labs. All rights reserved.

pub mod keys;
pub mod list;
pub mod state;
pub mod version;

#[cfg(feature = "net")]
mod net;
#[cfg(feature = "net")]
pub mod patch;
#[cfg(feature = "net")]
mod updater;

/// Downloads a file of at most `max` bytes (the release tool uses it to fetch what is already published).
#[cfg(feature = "make")]
pub fn fetch(url: &str, max: u64) -> Result<Vec<u8>> {
    net::Net::new(concat!("neonconnect-release/", env!("CARGO_PKG_VERSION")), "release-tool", std::env::var("NEONCONNECT_BEARER").ok().as_deref()).bytes_max(url, max)
}

#[cfg(feature = "net")]
pub use updater::{Check, Config, Release, Staged, Status, Updater};

/// The exit code a version uses to ask the starter to open the current version again (after an update or a roll back).
pub const RESTART_CODE: i32 = 75;
/// Set by the starter for the program it opens: the install folder.
pub const ENV_ROOT: &str = "NEONCONNECT_ROOT";
/// Set for the starter by a program that is about to exit: the starter waits for that process to end first, so apps
/// that allow only one copy of themselves don't turn the new one away.
pub const ENV_WAIT_PID: &str = "NEONCONNECT_WAIT_PID";
/// Set (to anything) when a supervisor runs the app through the starter for a task of its own, such as a service
/// manager's update job: the starter opens the current version once, with no trial counting and no restarts, and
/// passes its exit code on.
pub const ENV_SUPERVISOR: &str = "NEONCONNECT_SUPERVISOR";

/// Everything that can go wrong, in words a person can read.
#[derive(Debug)]
pub enum Error {
    /// A signature, a key, a checksum or a list's contents were not what they must be. Nothing was installed.
    Refused(String),
    /// The network or the update server did not answer as expected.
    Net(String),
    /// Reading or writing the install folder failed.
    Disk(String),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Refused(m) | Error::Net(m) | Error::Disk(m) => f.write_str(m),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Disk(e.to_string())
    }
}
pub type Result<T> = std::result::Result<T, Error>;

/// This computer's platform name in release lists: `windows-x86_64`, `linux-x86_64`, `linux-aarch64`, `macos-aarch64`...
pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Seconds since 1970.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Lowercase hex SHA-256 of bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(bytes))
}
/// Lowercase hex SHA-256 of a file, read in pieces.
pub fn sha256_file(path: &std::path::Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(hex(&h.finalize()));
        }
        h.update(&buf[..n]);
    }
}
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub(crate) fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
