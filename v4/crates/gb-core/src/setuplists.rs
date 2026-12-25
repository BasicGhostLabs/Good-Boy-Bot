//! The dashboard's Server lists page: the setup that used to be only in Discord commands, in one place. Counters
//! (`/server counter`), level role rewards (`/server levels reward-add`), roles given on join (`/roles autorole`)
//! and reaction roles (`/roles reactionrole`). Each list keeps the same storage and the same checks as its command,
//! so a change made here shows in Discord and the other way round.

use crate::bot::Directory;
use crate::roles::{emoji_key, grant_problem};
use crate::store::Data;
use crate::{Action, Db};
use serde_json::{json, Value};

const COUNTER_KEYS: [&str; 6] = ["members", "humans", "bots", "online", "boosts", "voice"];

fn data<'a>(db: &'a Db, guild: &'a str, module: &'static str) -> Data<'a> {
    Data { db, guild, module }
}
fn is_id(s: &str) -> bool {
    (15..=21).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}
fn ids(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Everything on the page.
pub fn view(db: &Db, guild: &str) -> Value {
    let counters: Vec<Value> = data(db, guild, crate::stats::MODULE)
        .list("counter:")
        .into_iter()
        .map(|(k, v)| json!({ "channel": k.trim_start_matches("counter:"), "template": v["template"] }))
        .collect();
    let mut rewards: Vec<(i64, String)> = data(db, guild, crate::levels::MODULE)
        .list("reward:")
        .into_iter()
        .filter_map(|(k, v)| Some((k.get(7..)?.parse().ok()?, v.as_str()?.to_string())))
        .collect();
    rewards.sort();
    let roles = data(db, guild, crate::roles::MODULE);
    let reaction: Vec<Value> = roles
        .list("rr:")
        .into_iter()
        .filter_map(|(k, v)| {
            let mut parts = k.splitn(3, ':').skip(1);
            let (message, emoji) = (parts.next()?.to_string(), parts.next()?.to_string());
            Some(json!({ "message": message, "emoji": emoji, "custom": is_id(&emoji), "role": v, "channel": roles.get(&format!("rrch:{message}")) }))
        })
        .collect();
    json!({
        "counters": counters,
        "counter_words": COUNTER_KEYS,
        "rewards": rewards.iter().map(|(l, r)| json!({ "level": l, "role": r })).collect::<Vec<_>>(),
        "autoroles": {
            "members": ids(&roles.get("autorole:members").unwrap_or_default()),
            "bots": ids(&roles.get("autorole:bots").unwrap_or_default()),
        },
        "reaction_roles": reaction,
    })
}

/// A channel whose name shows a live number. Gives what to say and the rename to do now.
pub fn counter_save(db: &Db, guild: &str, channel: &str, template: &str) -> Result<(String, Vec<Action>), String> {
    let t = template.trim();
    if !is_id(channel) {
        return Err("Pick a channel.".into());
    }
    if t.is_empty() || t.chars().count() > 90 {
        return Err("Write the channel's name, up to 90 characters.".into());
    }
    if !COUNTER_KEYS.iter().any(|k| t.contains(&format!("{{{k}}}"))) {
        return Err(format!("Put at least one number in the name: {}.", crate::stats::COUNTER_VARS));
    }
    data(db, guild, crate::stats::MODULE)
        .set(&format!("counter:{channel}"), &json!({ "template": t, "by": "dashboard" }));
    Ok((
        "Saved. The channel's name updates within 10 minutes (Discord's limit for renaming channels).".into(),
        vec![Action::Counters { items: vec![(channel.to_string(), t.to_string())] }],
    ))
}
pub fn counter_remove(db: &Db, guild: &str, channel: &str) {
    data(db, guild, crate::stats::MODULE).delete(&format!("counter:{channel}"));
}

/// A role members get when they reach a level.
pub fn reward_save(db: &Db, dir: &Directory, guild: &str, level: i64, role: &str) -> Result<String, String> {
    if !(1..=200).contains(&level) {
        return Err("The level must be a whole number from 1 to 200.".into());
    }
    if let Some(no) = grant_problem(dir, guild, role, None) {
        return Err(no.replace("**", ""));
    }
    data(db, guild, crate::levels::MODULE).set(&format!("reward:{level:04}"), &json!(role));
    Ok(format!(
        "Reaching level {level} now gives {}.",
        dir.role(guild, role).map(|r| r.name).unwrap_or_else(|| "that role".into())
    ))
}
pub fn reward_remove(db: &Db, guild: &str, level: i64) {
    data(db, guild, crate::levels::MODULE).delete(&format!("reward:{level:04}"));
}

/// The roles new members (or new bots) get when they join. At most 10 each.
pub fn autoroles_save(db: &Db, dir: &Directory, guild: &str, bots: bool, list: &[String]) -> Result<String, String> {
    let mut keep: Vec<String> = Vec::new();
    for r in list {
        if let Some(no) = grant_problem(dir, guild, r, None) {
            return Err(no.replace("**", ""));
        }
        if !keep.contains(r) {
            keep.push(r.clone());
        }
    }
    if keep.len() > 10 {
        return Err("Up to 10 roles each.".into());
    }
    let who = if bots { "bots" } else { "members" };
    data(db, guild, crate::roles::MODULE).set(&format!("autorole:{who}"), &json!(keep));
    Ok(format!("Saved. New {who} get {} when they join.", crate::card::count(keep.len() as i64, "role")))
}

/// A reaction that gives a role, on a message picked by its link. Good Boy adds the reaction itself.
pub fn reaction_role_add(
    db: &Db,
    dir: &Directory,
    guild: &str,
    link: &str,
    emoji: &str,
    role: &str,
) -> Result<(String, Vec<Action>), String> {
    // https://discord.com/channels/<server>/<channel>/<message>
    let parts: Vec<&str> = link.trim().trim_end_matches('/').rsplit('/').take(3).collect();
    let (message, channel, server) = match parts.as_slice() {
        [m, c, s] if is_id(m) && is_id(c) => (m.to_string(), c.to_string(), s.to_string()),
        _ => return Err("Paste the message's link: right-click the message in Discord > Copy Message Link.".into()),
    };
    if server != guild {
        return Err("That message is in another server.".into());
    }
    let emoji = emoji.trim();
    if emoji.is_empty() || emoji.chars().count() > 80 {
        return Err("Type or paste the emoji.".into());
    }
    if let Some(no) = grant_problem(dir, guild, role, None) {
        return Err(no.replace("**", ""));
    }
    let d = data(db, guild, crate::roles::MODULE);
    d.set(&format!("rr:{message}:{}", emoji_key(emoji)), &json!(role));
    d.set(&format!("rrch:{message}"), &json!(channel));
    Ok((
        format!(
            "Reacting with {emoji} on that message now gives {}.",
            dir.role(guild, role).map(|r| r.name).unwrap_or_else(|| "that role".into())
        ),
        vec![Action::React { channel, message, emoji: emoji.to_string() }],
    ))
}
pub fn reaction_role_remove(db: &Db, guild: &str, message: &str, emoji: &str) -> Result<(), String> {
    let d = data(db, guild, crate::roles::MODULE);
    let key = format!("rr:{message}:{}", emoji_key(emoji));
    if d.get(&key).is_none() {
        return Err("That reaction role is already gone.".into());
    }
    d.delete(&key);
    if d.list(&format!("rr:{message}:")).is_empty() {
        d.delete(&format!("rrch:{message}"));
    }
    Ok(())
}
