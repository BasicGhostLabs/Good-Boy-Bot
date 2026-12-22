//! Updating Good Boy, through NeonConnect (vendor/neonconnect). Good Boy asks basicghostlabs.com for the newest signed
//! release list, downloads only what changed beside the running version, and switches to it at a quiet moment. The new
//! version is on trial until a bot comes online (or the window has run a minute with no bot set to start); if it
//! crashes or never gets there, the last good version opens instead, by itself.
//!
//! Each kind of program has its own files: the window app, the program for hosts (no window) and the Linux server
//! program. Developer builds (no keys built in) never update.

use neonconnect::{Check, Config, Release, Staged, Updater};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Where Good Boy's updates live.
pub const BASE: &str = "https://basicghostlabs.com/v1/updates/goodboy/";
/// The keys every update must trace back to, built in by the release build (none in a developer build).
const ROOT_KEYS: Option<&str> = option_env!("NEONCONNECT_ROOT_KEYS");

/// Which program this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavor {
    /// The window app (Good-Boy-4.exe).
    App,
    /// The program without a window: hosts on Windows, and the Linux server version.
    Server,
}

/// The platform name in Good Boy's release lists.
pub fn platform(flavor: Flavor) -> String {
    let base = neonconnect::platform();
    match (std::env::consts::OS, flavor) {
        ("windows", Flavor::App) => base,
        _ => format!("{base}-server"),
    }
}
/// The program's file name inside a version folder (and the name older installs used).
pub fn entry(flavor: Flavor) -> &'static str {
    match (std::env::consts::OS, flavor) {
        ("windows", Flavor::App) => "Good-Boy-4.exe",
        ("windows", Flavor::Server) => "Good-Boy-4-no-window.exe",
        _ => "goodboy",
    }
}

/// The whole program's updates (one for every bot it runs).
pub struct Updates {
    up: Option<Arc<Updater>>,
    found: Mutex<Option<Release>>,
    staged: Mutex<Option<Staged>>,
    percent: AtomicI32,
}

static UPDATES: OnceLock<Updates> = OnceLock::new();

/// Sets up updates for this kind of program. Call once at start; later calls keep the first.
pub fn init(flavor: Flavor) -> &'static Updates {
    UPDATES.get_or_init(|| {
        let up = if cfg!(debug_assertions) {
            None
        } else {
            let cfg = Config::new("goodboy", BASE, gb_core::botnews::VERSION, entry(flavor))
                .root_keys(ROOT_KEYS.unwrap_or(""))
                .platform(&platform(flavor))
                .user_agent(&format!("GoodBoy/{} (https://basicghostlabs.com)", gb_core::botnews::VERSION));
            Updater::new(cfg).map(Arc::new)
        };
        Updates { up, found: Mutex::new(None), staged: Mutex::new(None), percent: AtomicI32::new(-1) }
    })
}
/// The program's updates (the window app's, if `init` was never called).
pub fn get() -> &'static Updates {
    init(Flavor::App)
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f).await.map_err(|e| e.to_string())
}

impl Updates {
    /// Can this copy update itself at all?
    pub fn can_install(&self) -> bool {
        self.up.is_some()
    }

    /// What the Updates page shows.
    pub fn status(&self) -> Value {
        let found = self.found.lock().unwrap().clone();
        let pct = self.percent.load(Ordering::Relaxed);
        let st = self.up.as_ref().map(|u| u.status());
        json!({
            "current": gb_core::botnews::VERSION,
            "available": found.map(|r| json!({ "version": r.version, "notes": r.notes, "size": r.max_download(), "urgent": r.urgent })),
            "percent": if pct >= 0 { json!(pct) } else { Value::Null },
            "can_install": self.up.is_some(),
            "previous": st.as_ref().and_then(|s| s.previous.clone()),
            "on_trial": st.as_ref().is_some_and(|s| s.on_trial),
            "rolled_back": st.as_ref().and_then(|s| s.rolled_back.as_ref().map(|r| json!({ "from": r.from, "to": r.to }))),
        })
    }

    /// Asks for the newest version. An install the publisher pulled back reports it as `go_back`.
    pub async fn check(&self) -> Result<Value, String> {
        let Some(up) = self.up.clone() else { return Ok(self.status()) };
        let got = blocking(move || up.check()).await?.map_err(|e| e.to_string())?;
        let mut go_back = Value::Null;
        *self.found.lock().unwrap() = match got {
            Check::Update(r) => Some(*r),
            Check::GoBack { to } => {
                go_back = json!(to);
                None
            }
            Check::UpToDate => None,
        };
        let mut s = self.status();
        s["go_back"] = go_back;
        Ok(s)
    }

    /// Downloads the update found by the last check beside the running version. Nothing changes until `apply`.
    pub async fn download(&'static self) -> Result<(), String> {
        let up = self.up.clone().ok_or("A development build does not update itself.")?;
        let rel =
            self.found.lock().unwrap().clone().ok_or("There is no update to install. Check for updates first.")?;
        if self.staged.lock().unwrap().as_ref().is_some_and(|s| s.version == rel.version) {
            return Ok(());
        }
        self.percent.store(0, Ordering::Relaxed);
        let got = blocking(move || {
            up.download(&rel, |done, total| {
                let p = (done * 100).checked_div(total).unwrap_or(100).min(100);
                get().percent.store(p as i32, Ordering::Relaxed);
            })
        })
        .await;
        self.percent.store(-1, Ordering::Relaxed);
        *self.staged.lock().unwrap() = Some(got?.map_err(|e| e.to_string())?);
        Ok(())
    }

    /// Makes the downloaded version the one that opens next. Returns the exit code to close the program with, so the
    /// new version starts (the bots must already be stopped).
    pub fn apply(&self) -> Result<i32, String> {
        let up = self.up.as_ref().ok_or("A development build does not update itself.")?;
        let staged = self.staged.lock().unwrap().clone().ok_or("The update is not downloaded yet.")?;
        up.apply(&staged).map_err(|e| e.to_string())?;
        up.restart_code().map_err(|e| e.to_string())
    }

    /// Back to the version before (the owner asked, or the publisher pulled this one). Returns the exit code to close with.
    pub fn roll_back(&self, why: &str) -> Result<i32, String> {
        let up = self.up.as_ref().ok_or("A development build does not update itself.")?;
        up.roll_back(why).map_err(|e| e.to_string())?;
        up.restart_code().map_err(|e| e.to_string())
    }

    /// This version works: it stops being on trial and older copies are cleaned up.
    pub fn mark_healthy(&self) {
        if let Some(up) = &self.up {
            let _ = up.mark_healthy();
        }
    }

    /// An automatic roll back the owner hasn't been told about (once): { from, to }.
    pub fn rollback_notice(&self) -> Option<Value> {
        let rb = self.up.as_ref()?.take_rollback_notice()?;
        Some(json!({ "from": rb.from, "to": rb.to, "why": rb.why }))
    }

    /// For the Linux update service, which judges health from outside the bots.
    pub fn updater(&self) -> Option<Arc<Updater>> {
        self.up.clone()
    }
}

/// Marks this version healthy once it has shown it works: a bot got past starting (online, or a problem Discord
/// reported, which an update didn't cause), or a minute passed with no bot set to start. A version that crashes first
/// never gets here, so the starter rolls it back after its trial starts.
pub async fn confirm_when_working(phases: impl Fn() -> Vec<crate::runner::Phase>) {
    use crate::runner::Phase;
    let started = std::time::Instant::now();
    loop {
        let now = phases();
        let past_starting = now.iter().any(|p| matches!(p, Phase::Online | Phase::Problem));
        let idle = !now.iter().any(|p| matches!(p, Phase::Starting));
        if past_starting || (idle && started.elapsed().as_secs() >= 60) {
            get().mark_healthy();
            return;
        }
        if started.elapsed().as_secs() > 10 * 60 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
}

/// Should the program without a window update itself? Not in a developer build, not when the owner turned it off
/// (GOODBOY_AUTO_UPDATE=off), and not under systemd: there the update service (`goodboy update`) does it from outside.
pub fn updates_itself() -> bool {
    get().can_install()
        && std::env::var_os("INVOCATION_ID").is_none()
        && !std::env::var("GOODBOY_AUTO_UPDATE").is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

/// For the program without a window: looks for updates a little after start and then every half hour, downloads them
/// while the bots keep running, and returns once one is set to open next. While music or text-to-speech plays it waits
/// (checking every five minutes, six hours at most) before switching. Returns the exit code to close with once the bots
/// are stopped. Never returns when the program doesn't update itself.
pub async fn wait_for_update(busy: impl Fn() -> bool) -> i32 {
    if !updates_itself() {
        return std::future::pending().await;
    }
    let u = get();
    tokio::time::sleep(std::time::Duration::from_secs(20)).await;
    loop {
        let status = u.check().await.ok();
        let found = status.as_ref().is_some_and(|s| !s["available"].is_null());
        let go_back = status.as_ref().is_some_and(|s| !s["go_back"].is_null());
        let ready = if found {
            u.download().await.map_err(|why| eprintln!("The update could not be downloaded: {why}")).is_ok()
        } else {
            go_back
        };
        if ready {
            let mut waited = 0;
            while busy() && waited < 6 * 60 {
                tokio::time::sleep(std::time::Duration::from_secs(5 * 60)).await;
                waited += 5;
            }
            let done = if go_back { u.roll_back("the publisher pulled this version back") } else { u.apply() };
            match done {
                Ok(code) => return code,
                Err(why) => eprintln!("The update did not finish: {why}"),
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(30 * 60)).await;
    }
}

/// Tells Windows' installed-programs list which version is now installed, when Good Boy was installed with its installer
/// (the entry the installer made). Does nothing when there is no such entry, so a program run on its own is left alone.
pub fn note_version(version: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\BasicGhostLabsGoodBoy4";
        let run = |args: &[&str]| {
            std::process::Command::new("reg")
                .args(args)
                .creation_flags(0x0800_0000)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        };
        if run(&["query", key]) {
            run(&["add", key, "/v", "DisplayVersion", "/d", version, "/f"]);
        }
    }
    #[cfg(not(windows))]
    let _ = version;
}

/// Removes what the updater before NeonConnect left behind (4.1 and earlier swapped the program in place).
pub fn clean_up(exe: &Path) {
    let _ = std::fs::remove_file(exe.with_extension("exe.new"));
    let _ = std::fs::remove_file(exe.with_extension("exe.part"));
}

/// Is a process with this id still running?
pub fn running(pid: u32) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().any(|w| w == pid.to_string()))
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
}
/// Waits (up to `secs`) for the program that started an update to be gone. 4.1 and earlier start the new version with
/// `--updated <their id>`, so this is still how the first NeonConnect version takes over from them.
pub fn wait_for_exit(pid: u32, secs: u64) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    while running(pid) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_program_has_its_own_files() {
        // only Windows has a separate app; elsewhere both are the server program
        if cfg!(windows) {
            assert_ne!(platform(Flavor::App), platform(Flavor::Server));
        } else {
            assert_eq!(platform(Flavor::App), platform(Flavor::Server));
        }
        assert!(platform(Flavor::Server).ends_with("-server"));
        if cfg!(windows) {
            assert_eq!((entry(Flavor::App), entry(Flavor::Server)), ("Good-Boy-4.exe", "Good-Boy-4-no-window.exe"));
        } else {
            assert_eq!(entry(Flavor::Server), "goodboy");
        }
    }
    #[test]
    fn a_developer_build_never_updates() {
        // a build without keys has no updater, and every action says so instead of failing oddly
        // (release builds carry the keys, so there is nothing to check there)
        if ROOT_KEYS.is_some_and(|k| !k.trim().is_empty()) {
            return;
        }
        let u = get();
        assert!(!u.can_install());
        assert_eq!(u.status()["can_install"], false);
        assert!(u.apply().is_err() && u.roll_back("x").is_err());
        assert!(u.rollback_notice().is_none());
        u.mark_healthy();
    }
}
