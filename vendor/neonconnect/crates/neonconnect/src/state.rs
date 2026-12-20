//! The install folder and its state file, `neonconnect.json`. Shared by the starter (which reads it to know what to
//! open and rolls back) and the library inside the app (which changes it when an update is applied or proves itself).
//!
//! Every write goes to a temporary file first and is then renamed over the old one, so a power cut never leaves a
//! half-written state behind.

use crate::{version, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const STATE_FILE: &str = "neonconnect.json";
pub const VERSIONS: &str = "versions";
/// A version on trial gets this many starts to report healthy. On the next one, the last good version is opened instead.
pub const TRIAL_STARTS: u32 = 2;
/// How long the starter keeps watching a version on trial.
pub const TRIAL_SECONDS: u64 = 120;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct State {
    pub v: u32,
    pub app: String,
    /// The version the starter opens.
    pub current: String,
    /// The program inside the version's folder.
    pub entry: String,
    /// The starter's file name in the install folder.
    pub starter: String,
    /// Versions that have proven themselves, newest first.
    #[serde(default)]
    pub good: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial: Option<Trial>,
    /// Versions that failed here (or were withdrawn): never offered again.
    #[serde(default)]
    pub skip: Vec<String>,
    /// The last automatic roll back, until the app has told the person about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolled_back: Option<RolledBack>,
    /// The highest release-list sequence number seen, per channel.
    #[serde(default)]
    pub seq: BTreeMap<String, u64>,
    #[serde(default)]
    pub keys_seq: u64,
    /// A random id for this install, so gradual rollouts can pick installs fairly. Carries nothing about the person.
    #[serde(default)]
    pub install_id: String,
    #[serde(default)]
    pub last_check: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Trial {
    pub version: String,
    /// The version it replaced (kept on disk until the trial ends).
    pub from: String,
    pub starts: u32,
    pub since: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RolledBack {
    pub from: String,
    pub to: String,
    pub at: u64,
    pub why: String,
}

/// What the starter should open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub version: String,
    pub on_trial: bool,
}

impl State {
    /// The last good version other than the current one: where a roll back goes.
    pub fn previous(&self) -> Option<&str> {
        self.good.iter().map(String::as_str).find(|v| *v != self.current)
    }

    /// Called by the starter before each open. Counts a start for a version on trial, and rolls back first when it
    /// has used up its starts without reporting healthy.
    pub fn begin_launch(&mut self, now: u64) -> Launch {
        match &self.trial {
            Some(t) if t.version == self.current => {
                if t.starts >= TRIAL_STARTS && self.roll_back("it did not start properly", now) {
                    return Launch { version: self.current.clone(), on_trial: false };
                }
                if let Some(t) = &mut self.trial {
                    t.starts += 1;
                }
                Launch { version: self.current.clone(), on_trial: true }
            }
            Some(_) => {
                self.trial = None;
                Launch { version: self.current.clone(), on_trial: false }
            }
            None => Launch { version: self.current.clone(), on_trial: false },
        }
    }

    /// Goes back to the last good version, and never offers the current one again. False when there is nothing to go back to.
    pub fn roll_back(&mut self, why: &str, now: u64) -> bool {
        let target = self
            .trial
            .as_ref()
            .filter(|t| t.version == self.current && !t.from.is_empty())
            .map(|t| t.from.clone())
            .or_else(|| self.previous().map(str::to_string));
        let Some(to) = target else { return false };
        let from = std::mem::replace(&mut self.current, to.clone());
        if !self.skip.contains(&from) {
            self.skip.push(from.clone());
        }
        self.good.retain(|v| *v != from);
        self.trial = None;
        self.rolled_back = Some(RolledBack { from, to, at: now, why: why.to_string() });
        true
    }

    /// The running version works: it ends its trial and becomes the newest good version.
    pub fn mark_healthy(&mut self, running: &str) -> bool {
        if self.current != running {
            return false;
        }
        let changed = self.trial.is_some() || self.good.first().map(String::as_str) != Some(running);
        self.trial = None;
        self.good.retain(|v| v != running);
        self.good.insert(0, running.to_string());
        self.good.truncate(3);
        changed
    }

    /// Puts a downloaded version on trial.
    pub fn start_trial(&mut self, version: &str, now: u64) {
        let from = std::mem::replace(&mut self.current, version.to_string());
        self.trial = Some(Trial { version: version.to_string(), from, starts: 0, since: now });
    }

    /// The versions whose folders must stay: the current one, the one a roll back would open, and a trial's predecessor.
    pub fn keep(&self) -> Vec<String> {
        let mut out = vec![self.current.clone()];
        if let Some(t) = &self.trial {
            out.push(t.from.clone());
        }
        if let Some(p) = self.previous() {
            out.push(p.to_string());
        }
        out.retain(|v| !v.is_empty());
        out.dedup();
        out
    }
}

/// An install folder.
#[derive(Clone, Debug)]
pub struct Install {
    pub root: PathBuf,
}

impl Install {
    pub fn new(root: impl Into<PathBuf>) -> Install {
        Install { root: root.into() }
    }
    pub fn state_path(&self) -> PathBuf {
        self.root.join(STATE_FILE)
    }
    pub fn versions(&self) -> PathBuf {
        self.root.join(VERSIONS)
    }
    pub fn version_dir(&self, v: &str) -> PathBuf {
        self.versions().join(v)
    }
    /// The program for a version.
    pub fn entry_path(&self, state: &State, v: &str) -> PathBuf {
        let mut p = self.version_dir(v);
        for part in state.entry.split('/') {
            p.push(part);
        }
        p
    }
    pub fn starter_path(&self, state: &State) -> PathBuf {
        self.root.join(&state.starter)
    }

    pub fn load(&self) -> Result<State> {
        let text = std::fs::read(self.state_path())?;
        let s: State = serde_json::from_slice(&text).map_err(|_| Error::Disk("The update state file is damaged.".into()))?;
        if !version::folder_safe(&s.current) || !crate::list::safe_path(&s.entry) || !crate::list::safe_path(&s.starter) || s.starter.contains('/') {
            return Err(Error::Disk("The update state file is damaged.".into()));
        }
        Ok(s)
    }
    pub fn save(&self, s: &State) -> Result<()> {
        let tmp = self.root.join(format!("{STATE_FILE}.tmp"));
        let text = serde_json::to_vec_pretty(s).map_err(|e| Error::Disk(e.to_string()))?;
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, self.state_path())?;
        Ok(())
    }
    /// Loads, changes and saves the state in one step.
    pub fn update<T>(&self, f: impl FnOnce(&mut State) -> T) -> Result<T> {
        let mut s = self.load()?;
        let out = f(&mut s);
        self.save(&s)?;
        Ok(out)
    }

    /// Finds the install a program belongs to: from `NEONCONNECT_ROOT` (set by the starter), else by walking up from
    /// the program to a folder holding `neonconnect.json` and `versions/`. None for a program run on its own.
    pub fn find(exe: &Path) -> Option<(Install, String)> {
        let from_env = std::env::var_os(crate::ENV_ROOT).map(PathBuf::from);
        let candidates = from_env.into_iter().chain(exe.ancestors().skip(1).map(Path::to_path_buf));
        for root in candidates {
            let install = Install::new(&root);
            if !install.state_path().is_file() {
                continue;
            }
            let versions = install.versions();
            if let Ok(rest) = exe.strip_prefix(&versions) {
                if let Some(v) = rest.iter().next().and_then(|v| v.to_str()) {
                    if version::folder_safe(v) {
                        return Some((install, v.to_string()));
                    }
                }
            }
        }
        None
    }

    /// Deletes version folders that are no longer needed, and leftovers from earlier updates.
    pub fn tidy(&self, s: &State) {
        let keep = s.keep();
        if let Ok(list) = std::fs::read_dir(self.versions()) {
            for e in list.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if !keep.contains(&name) {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
        let _ = std::fs::remove_file(self.root.join(format!("{}.old", s.starter)));
        let _ = std::fs::remove_file(self.root.join(format!("{}.new", s.starter)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State { v: 1, app: "demo".into(), current: "1.0.0".into(), entry: "app".into(), starter: "App".into(), good: vec!["1.0.0".into()], ..Default::default() }
    }

    #[test]
    fn a_healthy_update_becomes_the_good_one() {
        let mut s = state();
        s.start_trial("1.1.0", 5);
        assert_eq!(s.begin_launch(6), Launch { version: "1.1.0".into(), on_trial: true });
        assert!(s.mark_healthy("1.1.0"));
        assert_eq!(s.trial, None);
        assert_eq!(s.good, vec!["1.1.0", "1.0.0"]);
        assert_eq!(s.previous(), Some("1.0.0"));
        assert_eq!(s.begin_launch(7), Launch { version: "1.1.0".into(), on_trial: false });
    }
    #[test]
    fn an_update_that_never_reports_healthy_is_rolled_back_on_the_third_start() {
        let mut s = state();
        s.start_trial("1.1.0", 5);
        assert!(s.begin_launch(6).on_trial);
        assert!(s.begin_launch(7).on_trial);
        let third = s.begin_launch(8);
        assert_eq!(third, Launch { version: "1.0.0".into(), on_trial: false });
        assert_eq!(s.skip, vec!["1.1.0"]);
        assert_eq!(s.rolled_back.as_ref().unwrap().from, "1.1.0");
        assert!(!s.mark_healthy("1.1.0"), "the failed one can't claim health afterward");
    }
    #[test]
    fn rolling_back_by_hand_goes_to_the_previous_good_version() {
        let mut s = state();
        s.start_trial("1.1.0", 1);
        s.mark_healthy("1.1.0");
        assert!(s.roll_back("asked for", 2));
        assert_eq!(s.current, "1.0.0");
        assert_eq!(s.good, vec!["1.0.0"]);
        assert!(!s.roll_back("again", 3), "nothing older to go to");
    }
    #[test]
    fn only_needed_versions_are_kept() {
        let mut s = state();
        s.good = vec!["1.1.0".into(), "1.0.0".into(), "0.9.0".into()];
        s.current = "1.1.0".into();
        s.start_trial("1.2.0", 1);
        let mut keep = s.keep();
        keep.sort();
        assert_eq!(keep, vec!["1.1.0", "1.2.0"]);
    }
    #[test]
    fn state_saves_and_the_install_is_found_from_the_program() {
        let d = tempfile::tempdir().unwrap();
        let i = Install::new(d.path());
        std::fs::create_dir_all(i.version_dir("1.0.0")).unwrap();
        i.save(&state()).unwrap();
        assert_eq!(i.load().unwrap(), state());
        let exe = i.entry_path(&state(), "1.0.0");
        std::fs::write(&exe, b"x").unwrap();
        let (found, v) = Install::find(&exe).unwrap();
        assert_eq!((found.root, v.as_str()), (d.path().to_path_buf(), "1.0.0"));
        assert!(Install::find(&d.path().join("loose.exe")).is_none());
        // and a damaged file is refused rather than trusted
        std::fs::write(i.state_path(), br#"{"v":1,"app":"x","current":"../..","entry":"app","starter":"App"}"#).unwrap();
        assert!(i.load().is_err());
    }
    #[test]
    fn tidy_keeps_what_is_needed() {
        let d = tempfile::tempdir().unwrap();
        let i = Install::new(d.path());
        let mut s = state();
        for v in ["0.9.0", "1.0.0", "1.1.0"] {
            std::fs::create_dir_all(i.version_dir(v)).unwrap();
        }
        s.start_trial("1.1.0", 1);
        s.mark_healthy("1.1.0");
        i.tidy(&s);
        assert!(!i.version_dir("0.9.0").exists());
        assert!(i.version_dir("1.0.0").exists() && i.version_dir("1.1.0").exists());
    }
}
