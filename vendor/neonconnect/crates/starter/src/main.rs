//! The starter: the small program in the install folder that every shortcut, Start menu entry and service points at.
//!
//! It opens the version `neonconnect.json` names and waits for it. When that version is on trial it also watches it:
//! a version that exits with an error before reporting healthy is opened again, and after its trial starts run out
//! the last good version is opened instead. A version that exits with the restart code (after an update or a roll
//! back) is followed by whichever version is current then. Any other exit code is passed on, so services and scripts
//! see the app's own result. With NEONCONNECT_SUPERVISOR set it only opens the current version, once, for a
//! supervisor's own task (no trial counting).
//! Build with `--features console` for a command-line program, so on Windows it keeps the console it was started from.
//!
//! Copyright (c) 2026 Basic Ghost Labs. All rights reserved.
#![cfg_attr(all(windows, not(feature = "console")), windows_subsystem = "windows")]

use neonconnect::state::{Install, State, TRIAL_SECONDS};
use neonconnect::{now, ENV_ROOT, ENV_SUPERVISOR, ENV_WAIT_PID, RESTART_CODE};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

/// The most times the starter opens a version in one go, so nothing can loop forever.
const MAX_ROUNDS: u32 = 8;

fn main() -> ExitCode {
    let Some(root) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) else {
        return ExitCode::from(1);
    };
    let install = Install::new(&root);
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let Some(pid) = std::env::var(ENV_WAIT_PID).ok().and_then(|p| p.parse::<u32>().ok()) {
        wait_for_exit(pid, Duration::from_secs(30));
        std::env::remove_var(ENV_WAIT_PID);
    }

    if std::env::var_os(ENV_SUPERVISOR).is_some() {
        // a supervisor's own task: open the current version once and touch nothing
        let Ok(state) = install.load() else { return ExitCode::from(1) };
        let code = Command::new(install.entry_path(&state, &state.current)).args(&args).env(ENV_ROOT, &root).status().ok().and_then(|s| s.code()).unwrap_or(1);
        return ExitCode::from(code.clamp(0, 255) as u8);
    }

    for _ in 0..MAX_ROUNDS {
        let Ok(mut state) = install.load() else { return ExitCode::from(1) };
        let launch = state.begin_launch(now());
        let program = install.entry_path(&state, &launch.version);
        if !program.is_file() {
            if !state.roll_back("its files are missing", now()) {
                return ExitCode::from(1);
            }
            let _ = install.save(&state);
            continue;
        }
        let _ = install.save(&state);

        let mut child = match Command::new(&program).args(&args).env(ENV_ROOT, &root).spawn() {
            Ok(c) => c,
            Err(_) => {
                if state.roll_back("it could not be opened", now()) {
                    let _ = install.save(&state);
                    continue;
                }
                return ExitCode::from(1);
            }
        };

        let status = if launch.on_trial {
            watch(&install, &launch.version, &mut child)
        } else {
            child.wait()
        };
        let code = status.ok().and_then(|s| s.code()).unwrap_or(1);
        if code == RESTART_CODE {
            continue;
        }
        if launch.on_trial && code != 0 && still_on_trial(&install, &launch.version) {
            // it failed before proving itself: open it again, and the trial count decides when to give up on it
            continue;
        }
        return ExitCode::from(code.clamp(0, 255) as u8);
    }
    ExitCode::from(1)
}

/// Waits for a version on trial, checking twice a second whether it has reported healthy.
fn watch(install: &Install, version: &str, child: &mut std::process::Child) -> std::io::Result<std::process::ExitStatus> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if !still_on_trial(install, version) || started.elapsed() > Duration::from_secs(TRIAL_SECONDS) {
            return child.wait();
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn still_on_trial(install: &Install, version: &str) -> bool {
    install.load().ok().and_then(|s: State| s.trial).is_some_and(|t| t.version == version)
}

/// Waits (up to `limit`) for the process that started this one to end.
#[cfg(windows)]
fn wait_for_exit(pid: u32, limit: Duration) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    // SAFETY: plain Win32 calls on a handle this function opens and closes itself
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, limit.as_millis() as u32);
            CloseHandle(h);
        }
    }
}
#[cfg(not(windows))]
fn wait_for_exit(pid: u32, limit: Duration) {
    let started = Instant::now();
    let proc = std::path::PathBuf::from(format!("/proc/{pid}"));
    while proc.exists() && started.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(100));
    }
}
