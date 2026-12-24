//! /server move: a server leaves a shared Good Boy for a bot of its own. The data itself is copied by gb-data
//! (`export_server` / `import_server`); this is what the bots say and do around it.

use crate::bot::Bot;
use crate::{tickets, Action, Area, Card};
use base64::Engine as _;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};

/// How long the old bot keeps its copy of a server that moved away, so the move can be undone.
pub const KEEP_DAYS: i64 = 30;
/// The most file data that goes with a move by code (the website takes up to 90 MB once packed).
pub const FILES_MOST: u64 = 60_000_000;
const DAY_MS: i64 = 86_400_000;

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
/// A path under the data folder that a server's file may be written to: plain names only, starting with `files`,
/// with a folder named for that server in it.
fn safe_file_path(rel: &str, guild: &str) -> Option<PathBuf> {
    let p = Path::new(rel);
    let parts: Vec<&str> = p
        .components()
        .map(|c| match c {
            Component::Normal(n) => n.to_str(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    (parts.len() >= 3 && parts.len() <= 8 && parts[0] == "files" && parts[1..parts.len() - 1].contains(&guild))
        .then(|| parts.iter().collect())
}
/// Every file under `dir`, as paths relative to `base`.
fn walk(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(list) = std::fs::read_dir(dir) else { return };
    for e in list.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(base, &p, out);
        } else if let Ok(rel) = p.strip_prefix(base) {
            out.push(rel.to_path_buf());
        }
    }
}
fn rel_text(p: &Path) -> String {
    p.components().filter_map(|c| c.as_os_str().to_str()).collect::<Vec<_>>().join("/")
}

impl Bot {
    /// Drops everything held in memory for a server (its data was just replaced or removed).
    fn forget_held(&self, guild: &str) {
        self.settings.forget_guild(guild);
    }

    /// The old bot made a code: what the admin is shown.
    pub fn move_code_card(code: &str) -> Card {
        Card::new(Area::General).title("📦 Moving this server")
            .line(format!("Your code: **`{code}`**"))
            .line("1. Add your own Good Boy to this server (hosting, or the app on your PC).\n2. Run **`/server move`** on the new bot and put this code in the **code** box.\n3. Everything comes across: settings, levels, coins, warnings, tickets and the rest.")
            .line("-# The code works once, for an hour. Only you can see it. Once your new bot says it saved everything, I leave the server by myself. I keep a copy for 30 days: add me back and run `/server move` with the code `undo` to go back.")
            .private()
    }

    /// The new bot just brought a server's data in. Ticket panels are posted again from this bot (a bot can't press
    /// another bot's buttons); the rest of what the old bot posted is listed for the admin.
    pub fn moved_in(&self, guild: &str, rows: usize) -> (Card, Vec<Action>) {
        self.forget_held(guild);
        let mut out = Vec::new();
        let t = self.tickets(guild);
        let panels: Vec<Value> = self
            .db
            .get()
            .data_get(guild, tickets::MODULE, "panels")
            .ok()
            .flatten()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let _ = self.db.get().data_set(guild, tickets::MODULE, "panels", &Value::Array(Vec::new()));
        let mut reposted = 0;
        for p in &panels {
            let Some(channel) = p["channel"].as_str() else { continue };
            let text = self
                .db
                .get()
                .data_get(guild, tickets::MODULE, &format!("panelText:{channel}"))
                .ok()
                .flatten()
                .unwrap_or(Value::Null);
            let posted: Vec<Action> = t
                .post_panel(channel, text["title"].as_str(), text["description"].as_str())
                .into_iter()
                .filter(|a| matches!(a, Action::Post { .. }))
                .collect();
            if !posted.is_empty() {
                reposted += 1;
            }
            out.extend(posted);
        }
        let mut card = Card::new(Area::General).title("📦 Server moved in")
            .line(format!("Everything came across ({rows} saved things): settings, features, levels, coins, warnings, tickets and the rest. The old bot deletes its copy and leaves by itself."));
        if reposted > 0 {
            card = card.line(format!(
                "I posted your {reposted} ticket panel{} again, from me.",
                if reposted == 1 { "" } else { "s" }
            ));
        }
        card = card.line("Buttons the old bot posted only work while it's here. Post these again from me if you use them: role menus (`/roles rolemenu`), the verify button (`/server verify`), giveaways still running (`/staff giveaway`), and voice room panels (`/server voicehub`). You can delete the old ones.");
        (card.private(), out)
    }

    /// The old bot: the new bot has saved the server's data, so this copy leaves the database. It is kept as a file
    /// for 30 days first (see `restore_kept`), so a move can be undone; the server's pictures and songs stay on disk
    /// until then too.
    pub fn moved_out(&self, guild: &str) -> Result<usize, String> {
        self.keep_copy(guild)?;
        let n = self.db.get().forget_server(guild).map_err(|e| e.to_string())?;
        self.forget_held(guild);
        Ok(n)
    }

    /// This bot's data folder (where eclipse.db is).
    pub fn data_dir(&self) -> Option<PathBuf> {
        self.db.get().path().parent().map(Path::to_path_buf)
    }
    /// The files a server's features keep on disk (pictures, rank backgrounds, greeting images, songs): everything
    /// under `files` in a folder named for the server. Paths are relative to the data folder.
    pub fn server_file_paths(&self, guild: &str) -> Vec<PathBuf> {
        let Some(dir) = self.data_dir() else { return Vec::new() };
        let mut all = Vec::new();
        walk(&dir, &dir.join("files"), &mut all);
        all.retain(|p| safe_file_path(&rel_text(p), guild).is_some());
        all.sort();
        all
    }
    /// The server's files for a move package, up to `most` bytes (smallest first, so the most files fit). Gives the
    /// files and the names of any left behind.
    pub fn server_files(&self, guild: &str, most: u64) -> (Value, Vec<String>) {
        let Some(dir) = self.data_dir() else { return (json!([]), Vec::new()) };
        let mut list: Vec<(PathBuf, u64)> = self
            .server_file_paths(guild)
            .into_iter()
            .map(|p| {
                let n = std::fs::metadata(dir.join(&p)).map(|m| m.len()).unwrap_or(0);
                (p, n)
            })
            .collect();
        list.sort_by_key(|x| x.1);
        let (mut used, mut out, mut left) = (0u64, Vec::new(), Vec::new());
        for (p, n) in list {
            let name = rel_text(&p);
            if used + n > most {
                left.push(name);
                continue;
            }
            let Ok(bytes) = std::fs::read(dir.join(&p)) else {
                left.push(name);
                continue;
            };
            used += n;
            out.push(json!({ "path": name, "b64": base64::engine::general_purpose::STANDARD.encode(bytes) }));
        }
        (Value::Array(out), left)
    }
    /// Writes a move package's files into this bot's data folder. Only paths inside `files`, in a folder named for
    /// this server, are written; anything else in the package is ignored. Gives how many were written.
    pub fn put_server_files(&self, guild: &str, files: &Value) -> usize {
        let Some(dir) = self.data_dir() else { return 0 };
        let mut n = 0;
        for f in files.as_array().into_iter().flatten() {
            let (Some(rel), Some(b64)) = (f["path"].as_str(), f["b64"].as_str()) else { continue };
            let Some(path) = safe_file_path(rel, guild) else { continue };
            let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) else { continue };
            let to = dir.join(path);
            if to.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && std::fs::write(&to, bytes).is_ok() {
                n += 1;
            }
        }
        n
    }
    /// Copies a server's files from another bot's data folder on this computer (the in-app move). Gives how many.
    pub fn copy_server_files(&self, from: &Bot, guild: &str) -> usize {
        let (Some(src), Some(dst)) = (from.data_dir(), self.data_dir()) else { return 0 };
        let mut n = 0;
        for p in from.server_file_paths(guild) {
            let to = dst.join(&p);
            if to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok())
                && std::fs::copy(src.join(&p), &to).is_ok()
            {
                n += 1;
            }
        }
        n
    }

    fn kept_dir(&self) -> Option<PathBuf> {
        self.data_dir().map(|d| d.join("moved-out"))
    }
    fn kept_file(&self, guild: &str) -> Option<PathBuf> {
        guild.bytes().all(|b| b.is_ascii_digit()).then(|| self.kept_dir().map(|d| d.join(format!("{guild}.json"))))?
    }
    /// Saves this bot's copy of a server to `moved-out/<server>.json` before it leaves the database.
    fn keep_copy(&self, guild: &str) -> Result<(), String> {
        let (Some(dir), Some(file)) = (self.kept_dir(), self.kept_file(guild)) else {
            return Err("That is not a server.".into());
        };
        let mut pack = self.db.get().export_server(guild, now_ms()).map_err(|e| e.to_string())?;
        pack["kept_at"] = json!(now_ms());
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not keep a copy: {e}"))?;
        let tmp = file.with_extension("part");
        std::fs::write(&tmp, serde_json::to_vec(&pack).map_err(|e| e.to_string())?)
            .and_then(|_| std::fs::rename(&tmp, &file))
            .map_err(|e| format!("Could not keep a copy, so nothing was deleted: {e}"))?;
        self.tidy_kept(now_ms());
        Ok(())
    }
    /// The copy kept of a server that moved away, while it is less than 30 days old.
    pub fn kept_copy(&self, guild: &str) -> Option<Value> {
        let v: Value = serde_json::from_slice(&std::fs::read(self.kept_file(guild)?).ok()?).ok()?;
        (now_ms() - v["kept_at"].as_i64().unwrap_or(0) < KEEP_DAYS * DAY_MS).then_some(v)
    }
    /// Removes kept copies older than 30 days, with the files of those servers if they never came back.
    pub fn tidy_kept(&self, now: i64) {
        let Some(dir) = self.kept_dir() else { return };
        let Ok(list) = std::fs::read_dir(&dir) else { return };
        for e in list.flatten() {
            let p = e.path();
            let Some(guild) = p.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
            let at = std::fs::read(&p)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .and_then(|v| v["kept_at"].as_i64())
                .unwrap_or(0);
            if now - at < KEEP_DAYS * DAY_MS {
                continue;
            }
            let back = self.db.get().guilds().map(|g| g.iter().any(|x| x.id == guild)).unwrap_or(false);
            if !back {
                if let Some(data) = self.data_dir() {
                    for f in self.server_file_paths(&guild) {
                        let _ = std::fs::remove_file(data.join(f));
                    }
                }
            }
            let _ = std::fs::remove_file(&p);
        }
    }
    /// `/server move code:undo` on the old bot, after it is added back: puts the copy it kept in place again.
    pub fn restore_kept(&self, guild: &str) -> Result<(Card, Vec<Action>), String> {
        let pack = self.kept_copy(guild).ok_or(
            "I have no copy of this server to put back. I keep one for 30 days after a server moves away from me.",
        )?;
        let moved = self.db.get().import_server(guild, &pack)?;
        if let Some(f) = self.kept_file(guild) {
            let _ = std::fs::remove_file(f);
        }
        let (_, actions) = self.moved_in(guild, moved.rows);
        let card = Card::new(Area::General)
            .title("📦 Move undone")
            .line(format!("I put back what I kept from before this server moved ({} saved things).", moved.rows))
            .line("-# If the other bot is still here, remove it so commands don't answer twice.")
            .private();
        Ok((card, actions))
    }
}
