//! More than one bot from one app. Each bot is a whole Good Boy of its own (its own token, name, picture, data,
//! licence and phone link); the app shows one at a time and switches between them. The first bot keeps the folder
//! and secrets every install always had, so nothing changes for someone with only one bot.
//!
//! The list lives in `bots.json` in the first bot's data folder. Every other bot's data is in `bots/<id>` next to it.
//! A server can be moved from one of these bots to another straight away, with no code and nothing sent anywhere.

use crate::{Desk, Folders};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The most bots one app runs. Each one is a full bot with its own connection to Discord.
pub const MOST_BOTS: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Entry {
    id: String,
    /// What the owner calls it (shown until Discord says the bot's own name).
    label: String,
}
#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    bots: Vec<Entry>,
    /// The bot the app showed last.
    #[serde(default)]
    showing: String,
}

pub struct Bots {
    first_data: PathBuf,
    list: Mutex<Vec<(Entry, Arc<Desk>)>>,
    showing: Mutex<String>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
/// Where an extra bot keeps its data.
fn folder_of(first_data: &Path, id: &str) -> PathBuf {
    first_data.parent().unwrap_or(first_data).join("bots").join(id)
}
fn clean_label(label: &str) -> String {
    label.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(40).collect()
}

impl Bots {
    /// Opens the first bot (always there) and every extra bot that was added.
    pub fn open(folders: Folders) -> Bots {
        let first_data = folders.data.clone();
        let saved: Saved = std::fs::read_to_string(first_data.join("bots.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let mut list = vec![(Entry { id: String::new(), label: String::new() }, Arc::new(Desk::new(folders)))];
        for e in saved.bots.into_iter().filter(|e| valid_id(&e.id)) {
            if list.iter().any(|(x, _)| x.id == e.id) {
                continue;
            }
            let desk = Desk::for_bot(Folders { data: folder_of(&first_data, &e.id), old_app_data: None }, &e.id);
            list.push((e, Arc::new(desk)));
        }
        let showing = if list.iter().any(|(e, _)| e.id == saved.showing) { saved.showing } else { String::new() };
        Bots { first_data, list: Mutex::new(list), showing: Mutex::new(showing) }
    }
    fn save(&self) -> Result<(), String> {
        let list = self.list.lock().unwrap_or_else(|p| p.into_inner());
        let saved = Saved {
            bots: list.iter().skip(1).map(|(e, _)| e.clone()).collect(),
            showing: self.showing.lock().unwrap_or_else(|p| p.into_inner()).clone(),
        };
        std::fs::create_dir_all(&self.first_data).map_err(|e| e.to_string())?;
        std::fs::write(
            self.first_data.join("bots.json"),
            serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }
    /// The first bot (the one updates and the program's own choices belong to).
    pub fn first(&self) -> Arc<Desk> {
        self.list.lock().unwrap_or_else(|p| p.into_inner())[0].1.clone()
    }
    /// Every bot, the first one first.
    pub fn all(&self) -> Vec<Arc<Desk>> {
        self.list.lock().unwrap_or_else(|p| p.into_inner()).iter().map(|(_, d)| d.clone()).collect()
    }
    pub fn get(&self, id: &str) -> Option<Arc<Desk>> {
        self.list.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|(e, _)| e.id == id).map(|(_, d)| d.clone())
    }
    /// The bot the app is showing now.
    pub fn current(&self) -> Arc<Desk> {
        let id = self.showing.lock().unwrap_or_else(|p| p.into_inner()).clone();
        self.get(&id).unwrap_or_else(|| self.first())
    }
    /// The bots for the switcher: who each is and how it is doing.
    pub fn view(&self) -> Value {
        let showing = self.current().bot_id.clone();
        let list = self.list.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let bots: Vec<Value> = list.iter().enumerate().map(|(n, (e, d))| {
            let live = d.runner.live();
            let name = live.name.clone().filter(|n| !n.is_empty()).or_else(|| (!e.label.is_empty()).then(|| e.label.clone())).unwrap_or_else(|| if n == 0 { "Good Boy".into() } else { format!("Bot {}", n + 1) });
            json!({ "id": e.id, "name": name, "label": e.label, "phase": live.phase, "servers": live.servers, "showing": e.id == showing, "set_up": d.prefs().setup_done, "first": n == 0 })
        }).collect();
        json!({ "bots": bots, "showing": showing, "most": MOST_BOTS })
    }
    /// Shows another bot in the app.
    pub fn switch(&self, id: &str) -> Result<Value, String> {
        if self.get(id).is_none() {
            return Err("That bot is not in this app any more.".into());
        }
        *self.showing.lock().unwrap_or_else(|p| p.into_inner()) = id.to_string();
        self.save()?;
        Ok(self.view())
    }
    /// Adds a new, empty bot and shows it (its setup asks for its own token). Returns the new bot's desk.
    pub fn add(&self, label: &str) -> Result<Arc<Desk>, String> {
        let label = clean_label(label);
        let desk = {
            let mut list = self.list.lock().unwrap_or_else(|p| p.into_inner());
            if list.len() >= MOST_BOTS {
                return Err(format!("One app runs up to {MOST_BOTS} bots."));
            }
            let id = (2..)
                .map(|n| format!("b{n}"))
                .find(|id| !list.iter().any(|(e, _)| &e.id == id) && !folder_of(&self.first_data, id).exists())
                .unwrap_or_default();
            let data = folder_of(&self.first_data, &id);
            std::fs::create_dir_all(&data).map_err(|e| format!("The new bot's folder could not be made: {e}"))?;
            let desk = Arc::new(Desk::for_bot(Folders { data, old_app_data: None }, &id));
            // its own phone page needs its own port when it is served from this computer
            let used: Vec<u16> = list.iter().map(|(_, d)| d.prefs().web_port).collect();
            let port = (47891..).find(|p| !used.contains(p)).unwrap_or(47891);
            // it looks like the rest of the app from the start
            let theme = list[0].1.prefs().theme;
            desk.prefs_set(&json!({ "web_port": port, "theme": theme }))?;
            list.push((Entry { id: id.clone(), label }, desk.clone()));
            *self.showing.lock().unwrap_or_else(|p| p.into_inner()) = id;
            desk
        };
        self.save()?;
        Ok(desk)
    }
    /// Renames a bot in the switcher (its name in Discord is changed on its own Bot page).
    pub fn rename(&self, id: &str, label: &str) -> Result<Value, String> {
        {
            let mut list = self.list.lock().unwrap_or_else(|p| p.into_inner());
            let e = list.iter_mut().find(|(e, _)| e.id == id).ok_or("That bot is not in this app any more.")?;
            e.0.label = clean_label(label);
        }
        self.save()?;
        Ok(self.view())
    }
    /// Takes an extra bot out of the app: it is stopped and its token and client secret are removed from this
    /// computer. Its data folder is kept (renamed), so nothing is lost by a wrong press. The first bot stays.
    pub async fn remove(&self, id: &str) -> Result<Value, String> {
        if id.is_empty() {
            return Err("The first bot stays. Remove its token on its Bot page instead.".into());
        }
        let desk = self.get(id).ok_or("That bot is not in this app any more.")?;
        desk.stop().await;
        let _ = desk.token_forget().await;
        let _ = desk.secret_forget();
        for slot in 1..=crate::secrets::MOST_HELPERS as usize {
            let _ = desk.helper_remove(slot).await;
        }
        desk.web_off();
        self.list.lock().unwrap_or_else(|p| p.into_inner()).retain(|(e, _)| e.id != id);
        let kept = folder_of(&self.first_data, &format!("removed-{id}-{}", now_ms() / 1000));
        let _ = std::fs::rename(&desk.folders.data, &kept);
        {
            let mut showing = self.showing.lock().unwrap_or_else(|p| p.into_inner());
            if showing.as_str() == id {
                showing.clear();
            }
        }
        self.save()?;
        let mut v = self.view();
        v["kept_in"] = json!(kept.display().to_string());
        Ok(v)
    }

    /// Where a server could move to from `from`: every other bot in the app, and whether each is ready
    /// (online and already in the server). An empty list means there is nowhere to move to, so no button shows.
    pub fn move_targets(&self, from: &str, guild: &str) -> Value {
        let list = self.list.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let view = self.view();
        let names: Vec<(String, String)> = view["bots"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|b| (b["id"].as_str().unwrap_or("").to_string(), b["name"].as_str().unwrap_or("").to_string()))
            .collect();
        let out: Vec<Value> = list
            .iter()
            .filter(|(e, _)| e.id != from)
            .map(|(e, d)| {
                let online = d.runner.live().phase == crate::Phase::Online;
                let here = d.guild_ids().iter().any(|g| g == guild);
                let name = names.iter().find(|(i, _)| i == &e.id).map(|x| x.1.clone()).unwrap_or_default();
                json!({ "id": e.id, "name": name, "online": online, "in_server": here, "set_up": d.prefs().setup_done })
            })
            .collect();
        json!(out)
    }

    /// Moves one server from one bot in this app to another: the data is copied across in this program (nothing is
    /// sent anywhere), the new bot posts the ticket panels again, and the old bot deletes its copy and leaves.
    /// Both bots must be online and the new one already in the server.
    pub fn move_server(&self, from: &str, to: &str, guild: &str) -> Result<Value, String> {
        if from == to {
            return Err("Pick a different bot to move this server to.".into());
        }
        let (Some(old), Some(new)) = (self.get(from), self.get(to)) else {
            return Err("That bot is not in this app any more.".into());
        };
        if !old.guild_ids().iter().any(|g| g == guild) {
            return Err("This bot is not in that server any more.".into());
        }
        if old.runner.live().phase != crate::Phase::Online {
            return Err("Start this bot first: it has to leave the server once the move is done.".into());
        }
        if new.runner.live().phase != crate::Phase::Online {
            return Err("Start the bot you're moving to first.".into());
        }
        if !new.guild_ids().iter().any(|g| g == guild) {
            return Err("Add the other bot to this server first (press Add it to the server), then try again.".into());
        }
        let old_bot = old.bot()?;
        let new_bot = new.bot()?;
        let package = old_bot.db.get().export_server(guild, now_ms()).map_err(|e| e.to_string())?;
        let moved = new_bot.db.get().import_server(guild, &package)?;
        let files = new_bot.copy_server_files(&old_bot, guild);
        let (_, actions) = new_bot.moved_in(guild, moved.rows);
        let reposted = actions.len();
        if !actions.is_empty() {
            new.runner.act(guild, actions)?;
        }
        // the copy is saved in the new bot, so the old one lets go of it (keeping a copy for 30 days) and leaves
        old_bot.moved_out(guild)?;
        old.runner.act(guild, vec![gb_core::Action::LeaveServer])?;
        Ok(json!({ "rows": moved.rows, "panels": reposted, "files": files }))
    }
    /// The link that adds one of the app's bots to a server (that server picked already).
    pub async fn invite(&self, id: &str, guild: &str) -> Result<String, String> {
        let desk = self.get(id).ok_or("That bot is not in this app any more.")?;
        let who = desk.token_test(None).await?;
        let app = who["id"]
            .as_str()
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .ok_or("Discord did not say which bot this is.")?;
        if !guild.bytes().all(|b| b.is_ascii_digit()) {
            return Err("That is not a server.".into());
        }
        Ok(format!("https://discord.com/oauth2/authorize?client_id={app}&scope=bot+applications.commands&permissions={}&guild_id={guild}&disable_guild_select=true", crate::desk::INVITE_PERMISSIONS))
    }
}

fn valid_id(id: &str) -> bool {
    id.len() >= 2 && id.len() <= 8 && id.starts_with('b') && id[1..].bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bots(tmp: &Path) -> Bots {
        Bots::open(Folders { data: tmp.join("Good Boy 4").join("data"), old_app_data: None })
    }
    #[test]
    fn one_bot_is_the_same_as_before_and_extra_bots_get_their_own_folder_and_port() {
        let tmp = tempfile::tempdir().unwrap();
        let b = bots(tmp.path());
        assert_eq!(b.all().len(), 1);
        assert_eq!(b.current().bot_id, "");
        assert_eq!(b.current().folders.data, tmp.path().join("Good Boy 4").join("data"));
        assert_eq!(b.view()["bots"].as_array().unwrap().len(), 1);
        assert_eq!(b.move_targets("", "1"), json!([]), "with one bot there is nowhere to move a server to");

        let two = b.add("  For the\u{7} SMP  ").unwrap();
        assert_eq!(two.bot_id, "b2");
        assert_eq!(two.folders.data, tmp.path().join("Good Boy 4").join("bots").join("b2"));
        assert!(two.folders.old_app_data.is_none(), "an extra bot never picks up Good Boy 3's data");
        assert_eq!(two.prefs().web_port, 47891);
        assert_eq!(b.current().bot_id, "b2", "the new bot is shown straight away");
        assert_eq!(b.view()["bots"][1]["label"], "For the SMP");
        assert_eq!(b.add("").unwrap().prefs().web_port, 47892);
        assert_eq!(b.move_targets("", "1").as_array().unwrap().len(), 2);

        // all of it is there again after a restart
        let again = bots(tmp.path());
        assert_eq!(again.all().iter().map(|d| d.bot_id.clone()).collect::<Vec<_>>(), ["", "b2", "b3"]);
        assert_eq!(again.current().bot_id, "b3");
        again.switch("").unwrap();
        assert_eq!(bots(tmp.path()).current().bot_id, "");
        assert!(again.switch("b9").is_err());
    }
    #[tokio::test]
    async fn removing_a_bot_keeps_its_data_and_never_removes_the_first() {
        let tmp = tempfile::tempdir().unwrap();
        let b = bots(tmp.path());
        let two = b.add("Second").unwrap();
        std::fs::write(two.folders.data.join("eclipse.db"), b"kept").unwrap();
        assert!(b.remove("").await.is_err());
        let v = b.remove("b2").await.unwrap();
        assert_eq!(b.all().len(), 1);
        assert_eq!(b.current().bot_id, "");
        let kept = PathBuf::from(v["kept_in"].as_str().unwrap());
        assert_eq!(std::fs::read(kept.join("eclipse.db")).unwrap(), b"kept");
        // the next bot does not reuse the old folder by accident
        assert_eq!(b.add("").unwrap().bot_id, "b2");
    }
    #[test]
    fn a_move_needs_two_different_bots_both_online() {
        let tmp = tempfile::tempdir().unwrap();
        let b = bots(tmp.path());
        b.add("").unwrap();
        assert!(b.move_server("", "", "1").is_err());
        assert!(b.move_server("", "b7", "1").is_err());
        let why = b.move_server("", "b2", "1").unwrap_err();
        assert!(why.contains("not in that server") || why.contains("Start"), "{why}");
    }
    #[test]
    fn only_short_bot_ids_are_read_back() {
        assert!(valid_id("b2") && valid_id("b10"));
        for bad in ["", "b", "../x", "b2/..", "c2", "b2x"] {
            assert!(!valid_id(bad), "{bad}");
        }
    }
}
