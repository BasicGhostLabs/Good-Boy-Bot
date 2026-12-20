//! The part an app calls. Everything here blocks, so an async app runs it on a blocking thread
//! (`tokio::task::spawn_blocking`) and a GUI app on a worker thread.
//!
//! ```no_run
//! # fn quiet_moment() -> bool { true }
//! use neonconnect::{Check, Config, Updater};
//! let cfg = Config::new("demo", "https://example.com/v1/updates/demo/", env!("CARGO_PKG_VERSION"), "demo.exe")
//!     .root_keys(option_env!("NEONCONNECT_ROOT_KEYS").unwrap_or(""));
//! let Some(up) = Updater::new(cfg) else { return }; // a developer build: no keys, no updates
//! up.mark_healthy().ok(); // once the app really works
//! if let Ok(Check::Update(release)) = up.check() {
//!     let staged = up.download(&release, |done, total| println!("{done} of {total}")).unwrap();
//!     if quiet_moment() {
//!         up.apply(&staged).unwrap();
//!         std::process::exit(up.restart_code().unwrap());
//!     }
//! }
//! ```

use crate::keys::{public_keys, Envelope};
use crate::list::{verify_keys, verify_release, FileEntry, Platform, ReleaseList};
use crate::net::{base_ok, join, Net};
use crate::state::{Install, RolledBack, State};
use crate::{hex, now, platform, sha256_file, version, Error, Result, ENV_ROOT, RESTART_CODE};
use ed25519_dalek::VerifyingKey;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How an app is set up for updates.
#[derive(Clone, Debug)]
pub struct Config {
    /// The app's name in release lists and on the server (`goodboy`).
    pub app: String,
    /// The folder the lists live in, ending in `/` (`https://example.com/v1/updates/goodboy/`).
    pub base_url: String,
    /// Channels to follow. The newest version on any of them is offered (a tester follows `beta` and `stable`).
    pub channels: Vec<String>,
    /// The root public keys, built into the app. Empty means a developer build that never updates.
    pub root_keys: String,
    /// The running version.
    pub version: String,
    /// The program's file name inside a version folder (`good-boy.exe`), used when an older single-file install moves
    /// to the NeonConnect layout.
    pub entry: String,
    pub user_agent: String,
    /// The platform name to look for in release lists (normally `platform()`; an app with two builds for one computer,
    /// such as a windowed and a server program, gives each its own name, like `windows-x86_64-server`).
    pub platform: String,
    /// Sent as `Authorization: Bearer ...` (for apps whose updates are only for signed-in people, like staff tools).
    pub bearer: Option<String>,
}

impl Config {
    pub fn new(app: &str, base_url: &str, version: &str, entry: &str) -> Config {
        Config {
            app: app.into(),
            base_url: base_url.into(),
            channels: vec!["stable".into()],
            root_keys: String::new(),
            version: version.into(),
            entry: entry.into(),
            user_agent: format!("neonconnect/{} ({app})", env!("CARGO_PKG_VERSION")),
            bearer: None,
            platform: platform(),
        }
    }
    pub fn root_keys(mut self, keys: &str) -> Config {
        self.root_keys = keys.into();
        self
    }
    pub fn channels(mut self, channels: &[&str]) -> Config {
        self.channels = channels.iter().map(|c| c.to_string()).collect();
        self
    }
    pub fn platform(mut self, name: &str) -> Config {
        self.platform = name.to_string();
        self
    }
    pub fn bearer(mut self, token: &str) -> Config {
        self.bearer = Some(token.to_string()).filter(|t| !t.is_empty());
        self
    }
    pub fn user_agent(mut self, ua: &str) -> Config {
        self.user_agent = ua.into();
        self
    }
}

/// What a check found.
#[derive(Clone, Debug)]
pub enum Check {
    UpToDate,
    Update(Box<Release>),
    /// The running version was withdrawn by the publisher. Call `roll_back`, then restart.
    GoBack { to: String },
}

/// A newer version that can be downloaded.
#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub urgent: bool,
    pub channel: String,
    files: Platform,
}

impl Release {
    /// The most this update downloads (whole files; patches make it much less).
    pub fn max_download(&self) -> u64 {
        self.files.files.iter().map(|f| f.full.size).sum::<u64>() + self.files.starter.as_ref().map_or(0, |s| s.full.size)
    }
}

/// A version downloaded, checked and unpacked beside the running one, ready for `apply`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staged {
    pub version: String,
}

/// For an app's Updates page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// Installed with the starter (updates and roll backs work).
    pub managed: bool,
    pub running: String,
    /// The version that opens next time (differs from `running` after `apply` until the restart).
    pub current: String,
    /// The version a roll back would open.
    pub previous: Option<String>,
    pub on_trial: bool,
    pub rolled_back: Option<RolledBack>,
    pub last_check: u64,
}

pub struct Updater {
    cfg: Config,
    roots: Vec<VerifyingKey>,
    exe: PathBuf,
    install: Mutex<Option<Install>>,
    net: Net,
}

fn random_id() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::fill(&mut b);
    hex(&b)
}

impl Updater {
    /// None for a developer build (no root keys) or a configuration that can't be used safely.
    pub fn new(cfg: Config) -> Option<Updater> {
        let roots = public_keys(&cfg.root_keys).ok().filter(|k| !k.is_empty())?;
        if !base_ok(&cfg.base_url) || cfg.channels.is_empty() || version::parse(&cfg.version).is_none() || !crate::list::safe_path(&cfg.entry) {
            return None;
        }
        let exe = std::env::current_exe().ok()?;
        Some(Self::with_exe(cfg, roots, exe))
    }

    /// For tests and for apps that know their program path better than the operating system does.
    pub fn with_exe(cfg: Config, roots: Vec<VerifyingKey>, exe: PathBuf) -> Updater {
        let found = Install::find(&exe).filter(|(_, v)| *v == cfg.version).map(|(i, _)| i);
        let id = found.as_ref().and_then(|i| i.load().ok()).map(|s| s.install_id).filter(|id| !id.is_empty()).unwrap_or_else(random_id);
        let net = Net::new(&cfg.user_agent, &id, cfg.bearer.as_deref());
        Updater { cfg, roots, exe, install: Mutex::new(found), net }
    }

    fn install(&self) -> Option<Install> {
        self.install.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn managed_install(&self) -> Result<(Install, State)> {
        let i = self.install().ok_or_else(|| Error::Disk("This copy was not installed with updates turned on.".into()))?;
        let s = i.load()?;
        Ok((i, s))
    }

    pub fn managed(&self) -> bool {
        self.install().is_some()
    }

    /// Asks the server for the newest version on the configured channels. An older single-file install is moved to the
    /// NeonConnect layout on the way (when the folder can be written), so it can update from then on.
    pub fn check(&self) -> Result<Check> {
        let state = self.install().and_then(|i| i.load().ok());
        let t = now();
        let keys_env = Envelope::parse(&self.net.bytes(&join(&self.cfg.base_url, "keys.json"))?)?;
        let keys = verify_keys(&keys_env, &self.roots, t, state.as_ref().map_or(0, |s| s.keys_seq))?;
        let signers = keys.signers(&self.cfg.app, &self.roots);

        let mut lists: Vec<ReleaseList> = Vec::new();
        let mut last_err = None;
        for ch in &self.cfg.channels {
            let min = state.as_ref().and_then(|s| s.seq.get(ch).copied()).unwrap_or(0);
            let got = self
                .net
                .bytes(&join(&self.cfg.base_url, &format!("{ch}.json")))
                .and_then(|b| Envelope::parse(&b))
                .and_then(|e| verify_release(&e, &signers, &self.cfg.app, ch, t, min));
            match got {
                Ok(l) => lists.push(l),
                Err(e) => last_err = Some(e),
            }
        }
        if lists.is_empty() {
            return Err(last_err.unwrap_or_else(|| Error::Net("No update channel answered.".into())));
        }

        if let Some(i) = self.install() {
            i.update(|s| {
                s.keys_seq = s.keys_seq.max(keys.seq);
                for l in &lists {
                    let seen = s.seq.entry(l.channel.clone()).or_insert(0);
                    *seen = (*seen).max(l.seq);
                }
                s.last_check = t;
            })?;
        } else if let Some(l) = lists.iter().find(|l| l.for_platform(&self.cfg.platform).is_some_and(|p| p.starter.is_some())) {
            // best effort: a folder that can't be written stays as it is and checks again next time
            let _ = self.migrate_legacy(l, keys.seq);
        }

        let me = &self.cfg.version;
        let state = self.install().and_then(|i| i.load().ok());
        if lists.iter().any(|l| l.withdrawn.iter().any(|w| w == me)) {
            if let Some(prev) = state.as_ref().and_then(|s| s.previous().map(str::to_string)) {
                if !lists.iter().any(|l| l.withdrawn.contains(&prev)) {
                    return Ok(Check::GoBack { to: prev });
                }
            }
        }
        let skip = state.map(|s| s.skip).unwrap_or_default();
        let best = lists
            .into_iter()
            .filter(|l| version::newer(&l.version, me) && !skip.contains(&l.version) && l.for_platform(&self.cfg.platform).is_some())
            .max_by(|a, b| version::compare(&a.version, &b.version));
        Ok(match best {
            Some(l) => {
                let files = l.for_platform(&self.cfg.platform).cloned().unwrap_or_else(|| unreachable!());
                Check::Update(Box::new(Release { version: l.version.clone(), notes: l.notes.clone(), urgent: l.urgent, channel: l.channel.clone(), files }))
            }
            None => Check::UpToDate,
        })
    }

    /// Downloads a version beside the running one: files that didn't change are copied, changed ones come as patches
    /// when there is one for the copy on disk, the rest whole. Every file is checked against the signed SHA-256.
    /// `progress` gets (bytes so far, bytes in all).
    pub fn download(&self, r: &Release, mut progress: impl FnMut(u64, u64)) -> Result<Staged> {
        let (i, s) = self.managed_install()?;
        let dest = i.version_dir(&r.version);
        if dest.is_dir() && self.complete(&dest, &r.files) {
            return Ok(Staged { version: r.version.clone() });
        }
        let part = i.versions().join(format!("{}.partial", r.version));
        let _ = std::fs::remove_dir_all(&part);
        std::fs::create_dir_all(&part)?;
        let here = i.version_dir(&s.current);

        // decide how each file arrives, so progress has a true total
        enum How<'a> {
            Copy(PathBuf),
            Patch(PathBuf, &'a crate::list::Patch),
            Whole,
        }
        let mut plan = Vec::new();
        let mut total = 0u64;
        for f in &r.files.files {
            let local = file_in(&here, &f.path);
            let local_sum = local.is_file().then(|| sha256_file(&local).ok()).flatten();
            let how = match &local_sum {
                Some(sum) if *sum == f.sha256 => How::Copy(local),
                Some(sum) => match f.patches.iter().find(|p| p.from == *sum) {
                    Some(p) => How::Patch(local, p),
                    None => How::Whole,
                },
                None => How::Whole,
            };
            total += match &how {
                How::Copy(_) => 0,
                How::Patch(_, p) => p.size,
                How::Whole => f.full.size,
            };
            plan.push((f, how));
        }
        let starter_new = r.files.starter.as_ref().filter(|st| sha256_file(&i.starter_path(&s)).ok().as_deref() != Some(st.sha256.as_str()));
        if let Some(st) = starter_new {
            total += st.full.size;
        }

        let mut done = 0u64;
        progress(0, total);
        let tmp = part.join(".download");
        for (f, how) in plan {
            let out = file_in(&part, &f.path);
            if let Some(dir) = out.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let bytes = match how {
                How::Copy(from) => {
                    std::fs::copy(&from, &out)?;
                    None
                }
                How::Patch(from, p) => {
                    let got = self.fetch_to(&join(&self.cfg.base_url, &p.url), &tmp, p.size, &mut done, total, &mut progress);
                    match got.and_then(|patch| crate::patch::apply(&std::fs::read(&from)?, &patch, f.size)) {
                        Ok(b) if crate::sha256_hex(&b) == f.sha256 => Some(b),
                        // a patch that fails is not fatal: fall back to the whole file
                        _ => Some(self.whole(f, &tmp, &mut done, total, &mut progress)?),
                    }
                }
                How::Whole => Some(self.whole(f, &tmp, &mut done, total, &mut progress)?),
            };
            if let Some(b) = bytes {
                std::fs::write(&out, b)?;
            }
            if sha256_file(&out)? != f.sha256 {
                return Err(Error::Refused(format!("{} did not match the signed list, so the update was thrown away.", f.path)));
            }
            set_exec(&out, f.exec);
        }
        if let Some(st) = starter_new {
            let b = self.whole(st, &tmp, &mut done, total, &mut progress)?;
            let p = i.root.join(format!("{}.new", s.starter));
            std::fs::write(&p, b)?;
            set_exec(&p, true);
        }
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&part, &dest)?;
        progress(total, total);
        Ok(Staged { version: r.version.clone() })
    }

    fn complete(&self, dir: &Path, p: &Platform) -> bool {
        p.files.iter().all(|f| sha256_file(&file_in(dir, &f.path)).ok().as_deref() == Some(f.sha256.as_str()))
    }

    fn fetch_to(&self, url: &str, tmp: &Path, size: u64, done: &mut u64, total: u64, progress: &mut impl FnMut(u64, u64)) -> Result<Vec<u8>> {
        let start = *done;
        let mut seen = 0u64;
        self.net.file(url, tmp, size, &mut |n| {
            seen += n;
            progress(start + seen, total.max(start + seen));
        })?;
        *done = start + size;
        Ok(std::fs::read(tmp)?)
    }

    fn whole(&self, f: &FileEntry, tmp: &Path, done: &mut u64, total: u64, progress: &mut impl FnMut(u64, u64)) -> Result<Vec<u8>> {
        let z = self.fetch_to(&join(&self.cfg.base_url, &f.full.url), tmp, f.full.size, done, total, progress)?;
        let b = crate::patch::decompress(&z, f.size)?;
        if crate::sha256_hex(&b) != f.sha256 {
            return Err(Error::Refused(format!("{} did not match the signed list, so the update was thrown away.", f.path)));
        }
        Ok(b)
    }

    /// Makes a downloaded version the one that opens next, on trial. Takes effect at the next start (`restart_code`).
    pub fn apply(&self, staged: &Staged) -> Result<()> {
        let (i, s) = self.managed_install()?;
        if !i.version_dir(&staged.version).is_dir() {
            return Err(Error::Disk("The update is not downloaded.".into()));
        }
        let starter = i.starter_path(&s);
        let new = i.root.join(format!("{}.new", s.starter));
        if new.is_file() {
            let old = i.root.join(format!("{}.old", s.starter));
            let _ = std::fs::remove_file(&old);
            // a running program may be renamed (also on Windows), not overwritten
            std::fs::rename(&starter, &old)?;
            if let Err(e) = std::fs::rename(&new, &starter) {
                let _ = std::fs::rename(&old, &starter);
                return Err(e.into());
            }
        }
        i.update(|s| s.start_trial(&staged.version, now()))
    }

    /// How to restart into the current version: exit with the returned code. When the starter opened this app it
    /// opens the current version again on that code; otherwise the starter is started here and 0 is returned.
    pub fn restart_code(&self) -> Result<i32> {
        if std::env::var_os(ENV_ROOT).is_some() {
            return Ok(RESTART_CODE);
        }
        let (i, s) = self.managed_install()?;
        std::process::Command::new(i.starter_path(&s))
            .args(std::env::args_os().skip(1))
            .env(crate::ENV_WAIT_PID, std::process::id().to_string())
            .current_dir(&i.root)
            .spawn()?;
        Ok(0)
    }

    /// The running version works. Ends its trial, makes it the newest good version and removes what isn't needed.
    pub fn mark_healthy(&self) -> Result<()> {
        let Some(i) = self.install() else { return Ok(()) };
        let me = self.cfg.version.clone();
        let s = i.update(|s| {
            s.mark_healthy(&me);
            s.clone()
        })?;
        i.tidy(&s);
        Ok(())
    }

    /// For a supervisor that judges health from outside (a service manager): the version that opens next works.
    pub fn confirm_current(&self) -> Result<()> {
        let (i, _) = self.managed_install()?;
        let s = i.update(|s| {
            let cur = s.current.clone();
            s.mark_healthy(&cur);
            s.clone()
        })?;
        i.tidy(&s);
        Ok(())
    }

    /// The state as the starter sees it (for supervisors).
    pub fn state(&self) -> Option<State> {
        self.install().and_then(|i| i.load().ok())
    }

    /// Goes back to the previous good version (the person asked, or the publisher withdrew this one). Restart after.
    pub fn roll_back(&self, why: &str) -> Result<String> {
        let (i, _) = self.managed_install()?;
        i.update(|s| s.roll_back(why, now()).then(|| s.current.clone()))?.ok_or_else(|| Error::Disk("There is no earlier version to go back to.".into()))
    }

    /// An automatic roll back the person hasn't been told about yet (once). Also tells the server, so a bad version is noticed.
    pub fn take_rollback_notice(&self) -> Option<RolledBack> {
        let i = self.install()?;
        let rb = i.update(|s| s.rolled_back.take()).ok().flatten()?;
        self.net.report(
            &join(&self.cfg.base_url, "report"),
            &serde_json::json!({ "event": "rolled-back", "from": rb.from, "to": rb.to, "why": rb.why, "platform": self.cfg.platform }),
        );
        Some(rb)
    }

    pub fn status(&self) -> Status {
        let s = self.install().and_then(|i| i.load().ok());
        Status {
            managed: s.is_some(),
            running: self.cfg.version.clone(),
            current: s.as_ref().map_or_else(|| self.cfg.version.clone(), |s| s.current.clone()),
            previous: s.as_ref().and_then(|s| s.previous().map(str::to_string)),
            on_trial: s.as_ref().is_some_and(|s| s.trial.is_some()),
            rolled_back: s.as_ref().and_then(|s| s.rolled_back.clone()),
            last_check: s.as_ref().map_or(0, |s| s.last_check),
        }
    }

    /// Moves a single-file install to the NeonConnect layout: the running program is copied into
    /// `versions/<version>/`, and the starter (from the signed list) takes its old name, so every shortcut keeps working.
    fn migrate_legacy(&self, list: &ReleaseList, keys_seq: u64) -> Result<()> {
        let p = list.for_platform(&self.cfg.platform).ok_or_else(|| Error::Refused("No files for this computer.".into()))?;
        let st = p.starter.as_ref().ok_or_else(|| Error::Refused("No starter in the list.".into()))?;
        let dir = self.exe.parent().ok_or_else(|| Error::Disk("The program has no folder.".into()))?.to_path_buf();
        let name = self.exe.file_name().and_then(|n| n.to_str()).ok_or_else(|| Error::Disk("The program's name can't be read.".into()))?.to_string();
        let install = Install::new(&dir);
        if install.state_path().exists() || !crate::list::safe_path(&name) {
            return Err(Error::Disk("This folder can't be moved to the new layout.".into()));
        }
        // fetch and check the starter before touching anything
        let tmp = dir.join(format!("{name}.download"));
        let mut done = 0;
        let starter = self.whole(st, &tmp, &mut done, 0, &mut |_, _| {});
        let _ = std::fs::remove_file(&tmp);
        let starter = starter?;

        let vdir = install.version_dir(&self.cfg.version);
        std::fs::create_dir_all(&vdir)?;
        let entry = file_in(&vdir, &self.cfg.entry);
        if let Some(d) = entry.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::copy(&self.exe, &entry)?;
        set_exec(&entry, true);
        let new = dir.join(format!("{name}.new"));
        std::fs::write(&new, &starter)?;
        set_exec(&new, true);

        let state = State {
            v: 1,
            app: self.cfg.app.clone(),
            current: self.cfg.version.clone(),
            entry: self.cfg.entry.clone(),
            starter: name.clone(),
            good: vec![self.cfg.version.clone()],
            install_id: random_id(),
            keys_seq,
            seq: [(list.channel.clone(), list.seq)].into_iter().collect(),
            last_check: now(),
            ..Default::default()
        };
        install.save(&state)?;
        let old = dir.join(format!("{name}.old"));
        let _ = std::fs::remove_file(&old);
        let swapped = std::fs::rename(&self.exe, &old).and_then(|_| std::fs::rename(&new, &self.exe).inspect_err(|_| {
            let _ = std::fs::rename(&old, &self.exe);
        }));
        if let Err(e) = swapped {
            let _ = std::fs::remove_file(install.state_path());
            let _ = std::fs::remove_file(&new);
            let _ = std::fs::remove_dir_all(install.versions());
            return Err(e.into());
        }
        *self.install.lock().unwrap_or_else(|e| e.into_inner()) = Some(install);
        Ok(())
    }
}

fn file_in(dir: &Path, rel: &str) -> PathBuf {
    let mut p = dir.to_path_buf();
    for part in rel.split('/') {
        p.push(part);
    }
    p
}

#[cfg(unix)]
fn set_exec(p: &Path, exec: bool) {
    use std::os::unix::fs::PermissionsExt;
    if exec {
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
    }
}
#[cfg(not(unix))]
fn set_exec(_: &Path, _: bool) {}
