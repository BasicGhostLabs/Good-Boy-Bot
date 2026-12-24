//! Copies of each channel's newest messages, so a server that gets wiped (channels deleted or emptied by a hacked
//! account or a raid) can have its chat put back. Good Boy keeps the newest messages of every channel as they are
//! sent (the moderation setting `keepMessages`, 200 by default), and when a lockdown starts it also reads each
//! channel's history to fill in older ones and takes a server backup. While the server is locked down nothing
//! saved is thrown away. Putting messages back posts them again through a webhook, under each author's name and
//! picture, with the time they were first sent. Discord's file links stop working after a day, so files are named,
//! not sent again.

use crate::moderation::MODULE;
use crate::store::Data;
use crate::{Db, MessageEvent, Settings};
use gb_data::backup::SavedMessage;

/// How many of each channel's newest messages to keep (0: none).
pub fn keep(settings: &Settings, guild: &str) -> i64 {
    settings.int(guild, MODULE, "keepMessages").clamp(0, 1000)
}
/// While a lockdown is on, nothing saved is removed (a wipe in progress mustn't take the copies with it).
pub fn frozen(db: &Db, guild: &str) -> bool {
    Data { db, guild, module: MODULE }.get("lockdown").is_some()
}
fn files_json(files: &[(String, String, u64)]) -> String {
    serde_json::to_string(&files.iter().take(10).map(|f| f.0.clone()).collect::<Vec<_>>())
        .unwrap_or_else(|_| "[]".into())
}

/// A message was sent: keep a copy (bots' messages are left out: their buttons can't come back to life).
pub fn on_message(db: &Db, settings: &Settings, ev: &MessageEvent) {
    let n = keep(settings, &ev.guild);
    if n == 0 || ev.author.bot || (ev.text.trim().is_empty() && ev.files.is_empty()) {
        return;
    }
    // threads come and go with their channel, so only channels are kept
    if ev.place.thread_of.is_some() {
        return;
    }
    let m = SavedMessage {
        id: ev.id.clone(),
        channel: ev.place.channel.clone(),
        author: ev.author.id.clone(),
        name: ev.author.name.clone(),
        avatar: ev.author.avatar.clone(),
        content: ev.text.clone(),
        files: files_json(&ev.files),
        at: ev.at_ms,
    };
    let db = db.get();
    // during a lockdown the newest copies are still added, but the old ones aren't pushed out
    let _ = if frozen_with(&db, &ev.guild) {
        db.message_save_missing(&ev.guild, &m).map(|_| ())
    } else {
        db.message_save(&ev.guild, &m, n)
    };
}
fn frozen_with(store: &gb_data::Store, guild: &str) -> bool {
    matches!(store.data_get(guild, MODULE, "lockdown"), Ok(Some(_)))
}
pub fn on_edit(db: &Db, guild: &str, id: &str, text: &str) {
    let _ = db.get().message_edit(guild, id, text);
}
/// One message deleted by its author or a moderator: its copy goes too (unless the server is locked down). Many at
/// once (a purge, a wipe) keep their copies, so they can be put back.
pub fn on_deleted(db: &Db, guild: &str, ids: &[String]) {
    if ids.len() != 1 || frozen(db, guild) {
        return;
    }
    let _ = db.get().message_forget(guild, &ids[0]);
}

/// Messages read from a channel's history (at a lockdown), added where there is no copy yet. Gives how many were new.
pub fn fill(db: &Db, guild: &str, list: &[SavedMessage]) -> usize {
    let db = db.get();
    list.iter()
        .filter(|m| !m.content.trim().is_empty() || m.files != "[]")
        .filter(|m| db.message_save_missing(guild, m).unwrap_or(false))
        .count()
}

/// What one saved message says when it is posted again: its text, its files by name, and when it was first sent.
pub fn repost_text(m: &SavedMessage) -> String {
    let files: Vec<String> = serde_json::from_str(&m.files).unwrap_or_default();
    let mut text = m.content.clone();
    if !files.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&files.iter().map(|f| format!("📎 {f}")).collect::<Vec<_>>().join("  "));
    }
    let when = format!("\n-# first sent <t:{}:f>", m.at / 1000);
    let room = 2000 - when.chars().count();
    let mut text: String = text.chars().take(room).collect();
    text.push_str(&when);
    text
}
/// The name a reposted message is shown under (Discord: 1 to 80 characters, never "discord" or "clyde").
pub fn repost_name(m: &SavedMessage) -> String {
    let raw = if m.name.trim().is_empty() { "Member".to_string() } else { m.name.clone() };
    let mut name: String = raw.chars().take(80).collect();
    if name.to_lowercase().contains("discord") {
        name = name.replace(['o', 'O'], "0");
    }
    if name.to_lowercase().contains("clyde") {
        name = name.replace(['e', 'E'], "3");
    }
    name
}
