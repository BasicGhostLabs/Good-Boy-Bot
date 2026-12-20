//! Files travel compressed with zstd, and new versions as patches from the old copy: zstd with the old file as its
//! reference ("patch-from" mode). A patch is usually a small fraction of the file. Every result is checked against
//! the SHA-256 in the signed list by the caller, so a bad patch can only fail, never install the wrong thing.

use crate::{Error, Result};
use std::io::Read;

/// Windows up to 2 GiB, enough for any single file a release may hold.
const MAX_WINDOW_LOG: u32 = 31;

#[cfg(feature = "make")]
fn window_log_for(len: usize) -> u32 {
    let mut log = 10;
    while log < MAX_WINDOW_LOG && (1usize << log) < len {
        log += 1;
    }
    log
}

fn read_capped(mut r: impl Read, max: u64) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    (&mut r).take(max + 1).read_to_end(&mut out).map_err(|_| Error::Refused("A downloaded file could not be unpacked, so it was refused.".into()))?;
    if out.len() as u64 > max {
        return Err(Error::Refused("A downloaded file unpacked bigger than the signed list says, so it was refused.".into()));
    }
    Ok(out)
}

/// Unpacks a whole file, refusing to produce more than `max` bytes.
pub fn decompress(data: &[u8], max: u64) -> Result<Vec<u8>> {
    let mut d = zstd::stream::read::Decoder::new(data).map_err(|e| Error::Disk(e.to_string()))?;
    d.window_log_max(MAX_WINDOW_LOG).map_err(|e| Error::Disk(e.to_string()))?;
    read_capped(d, max)
}

/// Rebuilds the new file from the old one and a patch, refusing to produce more than `max` bytes.
pub fn apply(old: &[u8], patch: &[u8], max: u64) -> Result<Vec<u8>> {
    let mut d = zstd::stream::read::Decoder::with_ref_prefix(patch, old).map_err(|e| Error::Disk(e.to_string()))?;
    d.window_log_max(MAX_WINDOW_LOG).map_err(|e| Error::Disk(e.to_string()))?;
    read_capped(d, max)
}

/// Compresses a whole file (release tool).
#[cfg(feature = "make")]
pub fn compress(data: &[u8]) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut e = zstd::stream::write::Encoder::new(Vec::new(), 19).map_err(|e| Error::Disk(e.to_string()))?;
    e.window_log(window_log_for(data.len()).clamp(20, 27)).map_err(|e| Error::Disk(e.to_string()))?;
    e.long_distance_matching(true).map_err(|e| Error::Disk(e.to_string()))?;
    e.include_checksum(true).map_err(|e| Error::Disk(e.to_string()))?;
    e.write_all(data)?;
    Ok(e.finish()?)
}

/// Makes a patch that turns `old` into `new` (release tool).
#[cfg(feature = "make")]
pub fn make(old: &[u8], new: &[u8]) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut e = zstd::stream::write::Encoder::with_ref_prefix(Vec::new(), 19, old).map_err(|e| Error::Disk(e.to_string()))?;
    e.window_log(window_log_for(old.len().max(new.len())).max(20)).map_err(|e| Error::Disk(e.to_string()))?;
    e.long_distance_matching(true).map_err(|e| Error::Disk(e.to_string()))?;
    e.include_checksum(true).map_err(|e| Error::Disk(e.to_string()))?;
    e.write_all(new)?;
    Ok(e.finish()?)
}

#[cfg(all(test, feature = "make"))]
mod tests {
    use super::*;

    fn program(seed: u64, len: usize) -> Vec<u8> {
        let mut x = seed;
        (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x % 251) as u8
            })
            .collect()
    }

    #[test]
    fn a_patch_rebuilds_the_new_file_and_is_small() {
        let old = program(1, 3_000_000);
        let mut new = old.clone();
        new.splice(1_000_000..1_000_000, program(2, 20_000));
        new[2_500_000..2_500_100].copy_from_slice(&program(3, 100));
        let p = make(&old, &new).unwrap();
        assert!(p.len() < 60_000, "patch is {} bytes", p.len());
        assert_eq!(apply(&old, &p, new.len() as u64).unwrap(), new);
        assert!(apply(&old, &p, new.len() as u64 - 1).is_err(), "more than promised is refused");
        assert!(apply(&program(9, 3_000_000), &p, new.len() as u64).map(|o| o != new).unwrap_or(true), "the wrong old file can't give the right result");
    }
    #[test]
    fn whole_files_round_trip_with_a_limit() {
        let data = program(4, 500_000);
        let z = compress(&data).unwrap();
        assert_eq!(decompress(&z, data.len() as u64).unwrap(), data);
        assert!(decompress(&z, 10).is_err());
        assert!(decompress(b"not zstd", 100).is_err());
    }
}
