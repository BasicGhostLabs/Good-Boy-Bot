//! neonconnect-release: the publisher's side of NeonConnect.
//!
//! ```text
//! neonconnect-release keygen <private-key-file>
//!     Makes a key pair. The private key goes to the file (keep a root key offline); the public half is printed.
//!
//! neonconnect-release keys --root <file> --key <public> [--key <public>...] [--apps a,b] [--days 3650] --out <dir>
//!     Signs keys.json with a root key: the release keys allowed to sign release lists.
//!
//! neonconnect-release publish --app <name> --channel <name> --version <v> --platform <name> --dir <folder>
//!         --entry <file> [--starter <file>] [--from <old folder>...] [--notes <file>] [--urgent] [--days 120] --out <dir>
//!     Adds one platform's files to <out>/<channel>.json (new version: a fresh list; same version: merged in), writes
//!     the compressed files and patches to <out>/blobs/, and signs the list with the release key.
//!
//! neonconnect-release pull --base <url> --app <name> --channel <name> [--platform <name> --to <folder>] --out <dir>
//!     Fetches what the server offers now: the release list into <out> (so `publish` merges into it and keeps its
//!     withdrawn versions), and with --platform/--to, that version's files for that platform (to make patches from).
//!     A channel with nothing on it yet is fine. NEONCONNECT_BEARER is sent for staff-only apps.
//!
//! neonconnect-release withdraw --app <name> --channel <name> --version <v> --out <dir>
//!     Pulls a version back: installs on it return to their last good version.
//!
//! neonconnect-release refresh --app <name> --channel <name> [--days 120] --out <dir>
//!     Signs the list again with a later expiry (run on a schedule so lists never run out).
//!
//! neonconnect-release verify --roots <public keys> --app <name> --channel <name> --out <dir>
//!     Checks the lists and every file in them, the same way an app does.
//! ```
//!
//! Private keys are read from a file (`--root`, `--release-key`) or the environment (`NEONCONNECT_ROOT_KEY`,
//! `NEONCONNECT_RELEASE_KEY`) and are never printed.
//!
//! Copyright (c) 2026 Basic Ghost Labs. All rights reserved.

use neonconnect::keys::{key_id, public_key, public_keys, public_text, Envelope, SigningKey};
use neonconnect::list::{self, Blob, FileEntry, KeyEntry, KeyList, Patch, Platform, ReleaseList};
use neonconnect::{now, patch, sha256_hex, version};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type Res<T> = Result<T, String>;

struct Args(Vec<(String, String)>, Vec<String>);
impl Args {
    fn parse(raw: &[String]) -> Args {
        let (mut named, mut free) = (Vec::new(), Vec::new());
        let mut it = raw.iter().peekable();
        while let Some(a) = it.next() {
            if let Some(k) = a.strip_prefix("--") {
                let v = match it.peek() {
                    Some(n) if !n.starts_with("--") => it.next().cloned().unwrap_or_default(),
                    _ => String::new(),
                };
                named.push((k.to_string(), v));
            } else {
                free.push(a.clone());
            }
        }
        Args(named, free)
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.0.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
    fn need(&self, k: &str) -> Res<&str> {
        self.get(k).filter(|v| !v.is_empty()).ok_or_else(|| format!("--{k} is needed"))
    }
    fn all(&self, k: &str) -> Vec<&str> {
        self.0.iter().filter(|(n, _)| n == k).map(|(_, v)| v.as_str()).collect()
    }
    fn has(&self, k: &str) -> bool {
        self.0.iter().any(|(n, _)| n == k)
    }
    fn days(&self, default: u64) -> Res<u64> {
        self.get("days").map_or(Ok(default), |d| d.parse().map_err(|_| "--days is a number".to_string()))
    }
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = raw.first().cloned() else {
        eprintln!("Commands: keygen, keys, publish, withdraw, refresh, verify. See the top of crates/release/src/main.rs.");
        return ExitCode::from(2);
    };
    let args = Args::parse(&raw[1..]);
    let r = match cmd.as_str() {
        "keygen" => keygen(&args),
        "keys" => keys(&args),
        "publish" => publish(&args),
        "withdraw" => withdraw(&args),
        "pull" => pull(&args),
        "refresh" => refresh(&args),
        "verify" => verify(&args),
        _ => Err(format!("Unknown command {cmd}.")),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn private_key(args: &Args, flag: &str, env: &str) -> Res<SigningKey> {
    let text = match args.get(flag) {
        Some(f) if !f.is_empty() => std::fs::read_to_string(f).map_err(|e| format!("Could not read --{flag}: {e}"))?,
        _ => std::env::var(env).map_err(|_| format!("Give --{flag} <file> or set {env}."))?,
    };
    SigningKey::parse(&text).map_err(|e| e.to_string())
}

fn keygen(args: &Args) -> Res<()> {
    let file = args.1.first().ok_or("Give the file to write the private key to.")?;
    if Path::new(file).exists() {
        return Err(format!("{file} already exists; refusing to overwrite a key."));
    }
    let k = SigningKey::generate();
    std::fs::write(file, k.to_pem()).map_err(|e| e.to_string())?;
    println!("Private key written to {file}. Keep it safe; it is never needed in chat or in a repository.");
    println!("Public key ({}): {}", key_id(&k.public()), public_text(&k.public()));
    Ok(())
}

fn write_json(path: &Path, env: &Envelope) -> Res<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(env).map_err(|e| e.to_string())?;
    std::fs::write(path, text + "\n").map_err(|e| format!("Could not write {}: {e}", path.display()))
}

fn keys(args: &Args) -> Res<()> {
    let root = private_key(args, "root", "NEONCONNECT_ROOT_KEY")?;
    let apps: Vec<String> = args.get("apps").unwrap_or("*").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let mut entries = Vec::new();
    for k in args.all("key") {
        let pk = public_key(k).map_err(|e| e.to_string())?;
        entries.push(KeyEntry { public: public_text(&pk), apps: apps.clone(), note: key_id(&pk) });
    }
    if entries.is_empty() {
        return Err("Give at least one --key (a release key's public half).".into());
    }
    let list = KeyList { kind: list::KEYS_KIND.into(), v: 1, seq: now(), expires: now() + args.days(3650)? * 86_400, keys: entries };
    let out = PathBuf::from(args.need("out")?).join("keys.json");
    write_json(&out, &root.sign(&serde_json::to_string(&list).map_err(|e| e.to_string())?))?;
    println!("Wrote {}", out.display());
    Ok(())
}

/// Every file under a folder, as (relative path with `/`, full path), in a stable order.
fn files_in(dir: &Path) -> Res<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| format!("Could not read {}: {e}", d.display()))?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p.strip_prefix(dir).map_err(|e| e.to_string())?.iter().map(|c| c.to_string_lossy().to_string()).collect::<Vec<_>>().join("/");
                out.push((rel, p));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Writes a blob once (blobs are named by what they hold, so the same one is never stored twice).
fn put_blob(out: &Path, name: &str, data: &[u8]) -> Res<Blob> {
    let path = out.join("blobs").join(name);
    std::fs::create_dir_all(path.parent().unwrap_or(out)).map_err(|e| e.to_string())?;
    if !path.exists() {
        std::fs::write(&path, data).map_err(|e| e.to_string())?;
    }
    Ok(Blob { url: format!("blobs/{name}"), size: data.len() as u64 })
}

fn entry_for(out: &Path, rel: &str, data: &[u8], exec: bool, olds: &[Vec<u8>]) -> Res<FileEntry> {
    let sha = sha256_hex(data);
    let full = put_blob(out, &format!("{sha}.zst"), &patch::compress(data).map_err(|e| e.to_string())?)?;
    let mut patches = Vec::new();
    for old in olds {
        let from = sha256_hex(old);
        if from == sha || patches.iter().any(|p: &Patch| p.from == from) {
            continue;
        }
        let p = patch::make(old, data).map_err(|e| e.to_string())?;
        // a patch only helps when it is clearly smaller than the whole file
        if (p.len() as u64) * 10 < full.size * 9 {
            let b = put_blob(out, &format!("{from}-{sha}.patch"), &p)?;
            patches.push(Patch { from, url: b.url, size: b.size });
        }
    }
    Ok(FileEntry { path: rel.to_string(), size: data.len() as u64, sha256: sha, exec, full, patches })
}

fn read_list(path: &Path) -> Res<Option<ReleaseList>> {
    if !path.exists() {
        return Ok(None);
    }
    let env = Envelope::parse(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    serde_json::from_str(&env.body).map(Some).map_err(|_| format!("{} is damaged.", path.display()))
}

fn sign_list(args: &Args, out: &Path, l: &ReleaseList) -> Res<()> {
    l.check().map_err(|e| e.to_string())?;
    let key = private_key(args, "release-key", "NEONCONNECT_RELEASE_KEY")?;
    let path = out.join(format!("{}.json", l.channel));
    write_json(&path, &key.sign(&serde_json::to_string(l).map_err(|e| e.to_string())?))?;
    println!("Signed {} ({} {} on {}, sequence {})", path.display(), l.app, l.version, l.channel, l.seq);
    Ok(())
}

fn next_seq(old: Option<&ReleaseList>) -> u64 {
    now().max(old.map_or(0, |o| o.seq + 1))
}

fn publish(args: &Args) -> Res<()> {
    let (app, channel, ver, plat) = (args.need("app")?, args.need("channel")?, args.need("version")?, args.need("platform")?);
    if version::parse(ver).is_none() || !version::folder_safe(ver) {
        return Err(format!("{ver} is not a version number."));
    }
    let dir = PathBuf::from(args.need("dir")?);
    let entry = args.need("entry")?;
    let out = PathBuf::from(args.need("out")?);

    // earlier copies of each file, for patches
    let mut olds: BTreeMap<String, Vec<Vec<u8>>> = BTreeMap::new();
    for from in args.all("from") {
        for (rel, p) in files_in(Path::new(from))? {
            olds.entry(rel).or_default().push(std::fs::read(&p).map_err(|e| e.to_string())?);
        }
    }
    let mut files = Vec::new();
    for (rel, p) in files_in(&dir)? {
        let data = std::fs::read(&p).map_err(|e| e.to_string())?;
        let exec = rel == entry || is_exec(&p);
        files.push(entry_for(&out, &rel, &data, exec, olds.get(&rel).map(Vec::as_slice).unwrap_or(&[]))?);
        println!("  {rel}: {} bytes, {} patch(es)", data.len(), files.last().map_or(0, |f: &FileEntry| f.patches.len()));
    }
    let starter = match args.get("starter").filter(|s| !s.is_empty()) {
        Some(s) => {
            let p = Path::new(s);
            let name = args.get("starter-name").filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
            Some(entry_for(&out, &name, &std::fs::read(p).map_err(|e| e.to_string())?, true, &[])?)
        }
        None => None,
    };
    let notes = match args.get("notes").filter(|n| !n.is_empty()) {
        Some(f) => std::fs::read_to_string(f).map_err(|e| e.to_string())?,
        None => String::new(),
    };

    let old = read_list(&out.join(format!("{channel}.json")))?;
    let mut l = match old.clone() {
        Some(o) if o.version == ver && o.app == app => o,
        o => ReleaseList {
            kind: list::RELEASE_KIND.into(),
            v: 1,
            app: app.into(),
            channel: channel.into(),
            seq: 0,
            issued: now(),
            expires: 0,
            version: ver.into(),
            notes: String::new(),
            urgent: false,
            withdrawn: o.map(|o| o.withdrawn).unwrap_or_default(),
            platforms: BTreeMap::new(),
        },
    };
    if !notes.is_empty() {
        l.notes = notes;
    }
    l.urgent |= args.has("urgent");
    l.seq = next_seq(old.as_ref());
    l.expires = now() + args.days(120)? * 86_400;
    l.platforms.insert(plat.into(), Platform { entry: entry.into(), starter, files });
    sign_list(args, &out, &l)
}

#[cfg(unix)]
fn is_exec(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}
#[cfg(not(unix))]
fn is_exec(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

fn existing(args: &Args) -> Res<(PathBuf, ReleaseList)> {
    let out = PathBuf::from(args.need("out")?);
    let channel = args.need("channel")?;
    let l = read_list(&out.join(format!("{channel}.json")))?.ok_or_else(|| format!("There is no {channel}.json in {}.", out.display()))?;
    if l.app != args.need("app")? {
        return Err("That list is for a different app.".into());
    }
    Ok((out, l))
}

fn pull(args: &Args) -> Res<()> {
    let base = args.need("base")?.trim_end_matches('/').to_string() + "/";
    let (app, channel) = (args.need("app")?, args.need("channel")?);
    let out = PathBuf::from(args.need("out")?);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let text = match neonconnect::fetch(&format!("{base}{channel}.json"), 1 << 20) {
        Ok(t) => t,
        Err(e) => {
            println!("Nothing published on {channel} yet ({e}); starting fresh.");
            return Ok(());
        }
    };
    let env = Envelope::parse(&text).map_err(|e| e.to_string())?;
    let l: ReleaseList = serde_json::from_str(&env.body).map_err(|_| "The published list is damaged.".to_string())?;
    if l.app != app || l.channel != channel {
        return Err("The published list is for a different app or channel.".into());
    }
    std::fs::write(out.join(format!("{channel}.json")), &text).map_err(|e| e.to_string())?;
    println!("Published now: {app} {} on {channel}.", l.version);
    if let (Some(plat), Some(to)) = (args.get("platform").filter(|p| !p.is_empty()), args.get("to").filter(|p| !p.is_empty())) {
        let Some(p) = l.for_platform(plat) else {
            println!("No {plat} files in it.");
            return Ok(());
        };
        let to = PathBuf::from(to);
        for f in &p.files {
            let url = if f.full.url.starts_with("https://") { f.full.url.clone() } else { format!("{base}{}", f.full.url) };
            let z = neonconnect::fetch(&url, f.full.size).map_err(|e| format!("{}: {e}", f.path))?;
            let data = patch::decompress(&z, f.size).map_err(|e| e.to_string())?;
            if sha256_hex(&data) != f.sha256 {
                return Err(format!("{}: the published file does not match its list.", f.path));
            }
            let dest = f.path.split('/').fold(to.clone(), |p, part| p.join(part));
            std::fs::create_dir_all(dest.parent().unwrap_or(&to)).map_err(|e| e.to_string())?;
            std::fs::write(&dest, data).map_err(|e| e.to_string())?;
        }
        println!("{} file(s) of {} {plat} saved to {} for patches.", p.files.len(), l.version, to.display());
    }
    Ok(())
}

fn withdraw(args: &Args) -> Res<()> {
    let ver = args.need("version")?;
    let (out, mut l) = existing(args)?;
    if l.version == ver {
        return Err(format!("{ver} is the version this list offers. Publish the version to go back to first (or a fix), then withdraw {ver}."));
    }
    if !l.withdrawn.iter().any(|w| w == ver) {
        l.withdrawn.push(ver.into());
    }
    l.seq = next_seq(Some(&l));
    sign_list(args, &out, &l)
}

fn refresh(args: &Args) -> Res<()> {
    let (out, mut l) = existing(args)?;
    l.seq = next_seq(Some(&l));
    l.expires = now() + args.days(120)? * 86_400;
    sign_list(args, &out, &l)
}

fn verify(args: &Args) -> Res<()> {
    let roots = public_keys(args.need("roots")?).map_err(|e| e.to_string())?;
    let out = PathBuf::from(args.need("out")?);
    let (app, channel) = (args.need("app")?, args.need("channel")?);
    let kenv = Envelope::parse(&std::fs::read(out.join("keys.json")).map_err(|e| format!("keys.json: {e}"))?).map_err(|e| e.to_string())?;
    let keys = list::verify_keys(&kenv, &roots, now(), 0).map_err(|e| e.to_string())?;
    let renv = Envelope::parse(&std::fs::read(out.join(format!("{channel}.json"))).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let l = list::verify_release(&renv, &keys.signers(app, &roots), app, channel, now(), 0).map_err(|e| e.to_string())?;
    for (plat, p) in &l.platforms {
        for f in p.files.iter().chain(p.starter.iter()) {
            let z = std::fs::read(out.join(&f.full.url)).map_err(|e| format!("{}: {e}", f.full.url))?;
            let data = patch::decompress(&z, f.size).map_err(|e| e.to_string())?;
            if sha256_hex(&data) != f.sha256 {
                return Err(format!("{plat} {}: the stored file does not match the list.", f.path));
            }
            for pt in &f.patches {
                std::fs::metadata(out.join(&pt.url)).map_err(|e| format!("{}: {e}", pt.url))?;
            }
        }
    }
    println!("{app} {} on {channel}: signed, {} platform(s), every file checks out.", l.version, l.platforms.len());
    Ok(())
}
