//! `goodboy update`: how a Linux server keeps Good Boy up to date. The bots run as locked-down services that can't
//! change the program, so this job (run as root by goodboy-update.timer every half hour) does it for them: it checks
//! for a new version, downloads it beside the running one, switches to it at night (3 to 5 AM, the server's own time),
//! restarts the bots and watches them. If any bot stops or keeps restarting in the first few minutes, it goes back to
//! the version before and restarts them again.
//!
//! /etc/goodboy/update.env can set GOODBOY_UPDATE_WHEN: night (the default), any (as soon as it is downloaded) or off.
//! An urgent fix (marked so by Basic Ghost Labs) and `goodboy update --now` don't wait for the night.

#[cfg(unix)]
pub fn supervise(now: bool) -> Result<(), String> {
    linux::supervise(now)
}
#[cfg(not(unix))]
pub fn supervise(_now: bool) -> Result<(), String> {
    Err("goodboy update is for Linux servers. On Windows, Good Boy updates itself while it runs.".into())
}

#[cfg(unix)]
mod linux {
    use gb_host::update::{init, Flavor};
    use neonconnect::{Check, Updater};
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::Duration;

    /// How long the bots must keep running on a new version before it counts as working.
    const WATCH_SECS: u64 = 150;

    pub fn supervise(now: bool) -> Result<(), String> {
        use std::os::unix::fs::MetadataExt;
        if std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(1) != 0 {
            return Err("Run it as root: sudo /opt/goodboy/goodboy update".into());
        }
        let Some(up) = init(Flavor::Server).updater() else {
            println!("This is a developer build, so it does not update itself.");
            return Ok(());
        };
        let when = std::env::var("GOODBOY_UPDATE_WHEN").unwrap_or_default().trim().to_ascii_lowercase();
        if when == "off" && !now {
            println!("Updates are turned off (GOODBOY_UPDATE_WHEN=off in /etc/goodboy/update.env).");
            return Ok(());
        }
        let bots = running_bots();

        // a switch an earlier run didn't get to judge (the machine restarted, or the job was stopped)
        if up.state().is_some_and(|s| s.trial.as_ref().is_some_and(|t| t.version == s.current)) {
            judge(&up, &bots, "the last update was never checked")?;
        }

        match up.check().map_err(|e| e.to_string())? {
            Check::UpToDate => println!("Good Boy is up to date."),
            Check::GoBack { to } => {
                println!("Basic Ghost Labs pulled this version back, so the bots go back to {to}.");
                up.roll_back("the publisher pulled this version back").map_err(|e| e.to_string())?;
                restart(&bots);
            }
            Check::Update(r) => {
                println!("Good Boy {} is out. Downloading it beside the running version...", r.version);
                let staged = up.download(&r, |_, _| {}).map_err(|e| e.to_string())?;
                let at_night = matches!(local_hour(), Some(3..=4));
                if !(now || r.urgent || when == "any" || at_night) {
                    println!("Downloaded. It is switched to between 3 and 5 AM (or now with: sudo /opt/goodboy/goodboy update --now).");
                    return Ok(());
                }
                up.apply(&staged).map_err(|e| e.to_string())?;
                println!("Switched to {}. Restarting the bots...", r.version);
                restart(&bots);
                judge(&up, &bots, "a bot did not keep running after the update")?;
            }
        }
        Ok(())
    }

    /// Watches the bots on the version that opens now: it works if it starts at all and every bot stays up without
    /// restarting. Otherwise back to the version before.
    fn judge(up: &Updater, bots: &[String], why: &str) -> Result<(), String> {
        let works = starts() && {
            let before: Vec<u64> = bots.iter().map(|b| restarts(b)).collect();
            let secs = std::env::var("GOODBOY_UPDATE_WATCH").ok().and_then(|s| s.parse().ok()).unwrap_or(WATCH_SECS);
            std::thread::sleep(Duration::from_secs(secs));
            bots.iter().zip(before).all(|(b, n)| active(b) && restarts(b) == n)
        };
        if works {
            up.confirm_current().map_err(|e| e.to_string())?;
            println!("The new version works. The bots stay on it.");
            return Ok(());
        }
        let to = up.roll_back(why).map_err(|e| e.to_string())?;
        println!("The new version did not work ({why}), so the bots went back to {to}.");
        restart(bots);
        Ok(())
    }

    /// Can the version that opens now start at all? (Asks it for its version through the starter.)
    fn starts() -> bool {
        let Some(root) = std::env::current_exe()
            .ok()
            .and_then(|e| e.ancestors().find(|d| d.join("neonconnect.json").is_file()).map(PathBuf::from))
        else {
            return false;
        };
        Command::new(root.join("goodboy"))
            .arg("--version")
            .env(neonconnect::ENV_SUPERVISOR, "1")
            .output()
            .is_ok_and(|o| o.status.success())
    }

    /// The bots that are running now (goodboy4@<name>).
    fn running_bots() -> Vec<String> {
        let out = Command::new("systemctl")
            .args(["list-units", "--type=service", "--state=active", "--plain", "--no-legend", "goodboy4@*"])
            .output();
        out.map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| l.split_whitespace().next().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
    }
    fn restart(bots: &[String]) {
        if !bots.is_empty() {
            let _ = Command::new("systemctl").arg("restart").args(bots).status();
        }
    }
    fn show(bot: &str, what: &str) -> String {
        Command::new("systemctl")
            .args(["show", "-p", what, "--value", bot])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    }
    fn active(bot: &str) -> bool {
        show(bot, "ActiveState") == "active"
    }
    fn restarts(bot: &str) -> u64 {
        show(bot, "NRestarts").parse().unwrap_or(0)
    }
    /// The hour on the server's own clock.
    fn local_hour() -> Option<u32> {
        let out = Command::new("date").arg("+%H").output().ok()?;
        String::from_utf8_lossy(&out.stdout).trim().parse().ok()
    }
}
