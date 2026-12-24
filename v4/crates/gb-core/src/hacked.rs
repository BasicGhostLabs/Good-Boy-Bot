//! Hacked accounts. A stolen account usually posts the same scam (a "free Nitro" or "$50 Steam gift" link, or the
//! same pictures) in channel after channel within seconds. When one account does that, Good Boy removes those
//! messages, keeps removing anything new from it, warns the channel not to click, tells staff, and locks the account
//! until staff say it is safe: a timeout, and its roles with dangerous permissions taken away (given back with one
//! button). Discord doesn't let any bot time out, kick, ban or take roles from the server owner, or time out an
//! administrator; for those accounts Good Boy can only remove what they post, which it keeps doing for a day.

use crate::bot::Directory;
use crate::moderation::{BAN, KICK, MODULE, TIMEOUT};
use crate::perms::{self, ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_GUILD, MANAGE_MESSAGES, MODERATE_MEMBERS};
use crate::store::Data;
use crate::{Action, Area, ButtonEvent, ButtonStyle, Card, Db, Member, MessageEvent, Settings};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

/// How long the messages of one account are compared.
const WINDOW_MS: i64 = 90_000;
/// How long a flagged account's new messages keep being removed (unless staff say it's safe sooner).
const HOLD_MS: i64 = 24 * 3_600_000;
/// Permissions that make a role dangerous in a stolen account's hands (the anti-nuke list).
const DANGEROUS: u64 = crate::shield::DANGEROUS;
const STAFF: u64 = ADMINISTRATOR | MANAGE_GUILD | BAN_MEMBERS | KICK_MEMBERS | MODERATE_MEMBERS | MANAGE_MESSAGES;

type Seen = Vec<(i64, String, String, String)>; // (when, message, channel, what it said)
static SEEN: Mutex<Option<HashMap<String, Seen>>> = Mutex::new(None);

/// The same message (text and file names), however it is spaced or capitalized.
fn signature(ev: &MessageEvent) -> String {
    let text: String = ev.text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut files: Vec<String> = ev.files.iter().map(|f| f.0.to_lowercase()).collect();
    files.sort();
    format!("{text}|{}", files.join(","))
}
fn has_link(text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains("http://") || t.contains("https://") || t.contains("discord.gg/") || t.contains("www.")
}
/// The permission bits a member has from their roles (and everyone's role).
pub fn perms_of(dir: &Directory, guild: &str, m: &Member) -> u64 {
    if m.perms != 0 {
        return m.perms;
    }
    match dir.power_of(guild, &m.id, &m.roles) {
        0 => m.roles.iter().filter_map(|r| dir.role(guild, r)).fold(0, |a, r| a | r.perms),
        p => p,
    }
}
fn top(dir: &Directory, guild: &str, m: &Member) -> i64 {
    m.roles.iter().filter_map(|r| dir.role(guild, r)).map(|r| r.position).max().unwrap_or(0)
}

/// A message: removed at once when its account is held, and checked for the hacked-account pattern.
pub fn on_message(db: &Db, settings: &Settings, dir: &Directory, server: &str, ev: &MessageEvent) -> Vec<Action> {
    if ev.author.bot || dir.me().as_deref() == Some(ev.author.id.as_str()) {
        return Vec::new();
    }
    let mode = settings.text(&ev.guild, MODULE, "hackedAction").unwrap_or_else(|| "lock".into());
    if mode == "off" {
        return Vec::new();
    }
    let data = Data { db, guild: &ev.guild, module: MODULE };
    let key = format!("hacked:{}", ev.author.id);
    if let Some(h) = data.get(&key) {
        if h["until"].as_i64().unwrap_or(0) > ev.at_ms {
            return vec![Action::Delete { channel: ev.place.channel.clone(), message: ev.id.clone() }];
        }
        data.delete(&key);
    }
    let everyone = ev.text.contains("@everyone") || ev.text.contains("@here");
    let scam = crate::automod::scam_reason(&ev.text);
    // plain chat is never counted: only links, files, @everyone and scams
    if !(has_link(&ev.text) || !ev.files.is_empty() || everyone || scam.is_some()) {
        return Vec::new();
    }
    let sig = signature(ev);
    let list = {
        let mut all = SEEN.lock().unwrap_or_else(|p| p.into_inner());
        let map = all.get_or_insert_with(HashMap::new);
        if map.len() > 20_000 {
            map.retain(|_, l| l.last().is_some_and(|e| ev.at_ms - e.0 < WINDOW_MS));
        }
        let l = map.entry(format!("{}:{}", ev.guild, ev.author.id)).or_default();
        l.retain(|e| ev.at_ms - e.0 < WINDOW_MS);
        l.push((ev.at_ms, ev.id.clone(), ev.place.channel.clone(), sig.clone()));
        l.clone()
    };
    let same: Vec<&(i64, String, String, String)> = list.iter().filter(|e| e.3 == sig).collect();
    let mut channels: Vec<&str> = same.iter().map(|e| e.2.as_str()).collect();
    channels.sort();
    channels.dedup();
    let n = channels.len() as i64;
    let need = settings.int(&ev.guild, MODULE, "hackedChannels").clamp(2, 10);
    let owner = dir.owner(&ev.guild);
    let is_owner = owner.as_deref() == Some(ev.author.id.as_str());
    let bits = perms_of(dir, &ev.guild, &ev.author);
    let staff = is_owner || bits & STAFF != 0;
    // staff post announcements in a few channels, so their accounts need a scam, or far more channels, to count
    let hit =
        if staff { n >= need && (scam.is_some() || n >= need * 2) } else { n >= need || (n >= 2 && scam.is_some()) };
    if !hit {
        return Vec::new();
    }
    if let Some(all) = SEEN.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
        all.remove(&format!("{}:{}", ev.guild, ev.author.id));
    }

    let mut out: Vec<Action> =
        same.iter().map(|e| Action::Delete { channel: e.2.clone(), message: e.1.clone() }).collect();
    // what the bot can lock: the owner never, administrators can't be timed out, and only roles below the bot's
    let mine = dir.my_top(&ev.guild).unwrap_or(0);
    let below_me = top(dir, &ev.guild, &ev.author) < mine;
    let mut timed = false;
    let mut taken: Vec<String> = Vec::new();
    let mut cant: Option<&str> = None;
    if mode == "lock" {
        if is_owner {
            cant = Some("Discord doesn't let any bot time out, kick, ban or take roles from the server owner");
        } else if !below_me {
            cant = Some("their highest role is above mine (move Good Boy's role higher in Server Settings > Roles)");
        } else {
            if bits & ADMINISTRATOR == 0 {
                timed = true;
                out.push(Action::Timeout {
                    user: ev.author.id.clone(),
                    until_ms: Some(ev.at_ms + HOLD_MS),
                    reason: "Looks hacked: the same message in many channels".into(),
                    case: 0,
                });
            } else {
                cant = Some("Discord doesn't allow timing out an administrator, so I took their roles instead");
            }
            taken = ev
                .author
                .roles
                .iter()
                .filter(|r| {
                    dir.role(&ev.guild, r).is_some_and(|f| !f.managed && f.perms & DANGEROUS != 0 && f.position < mine)
                })
                .cloned()
                .collect();
            if !taken.is_empty() {
                out.push(Action::Roles {
                    user: ev.author.id.clone(),
                    add: Vec::new(),
                    remove: taken.clone(),
                    reason: "Looks hacked: roles with dangerous permissions taken until staff check".into(),
                });
            }
        }
    }
    let sample: String = ev.text.chars().take(200).collect();
    data.set(&key, &json!({ "at": ev.at_ms, "until": ev.at_ms + HOLD_MS, "timed": timed, "roles": taken, "channels": n, "sample": sample }));

    let warning = Card::new(Area::Moderation).line(format!("⚠️ <@{}>'s account looks hacked: it posted the same thing in {n} channels. I removed those messages. **Don't open links or files it sent.**", ev.author.id));
    // staff
    let mut lines = vec![format!(
        "<@{}> posted the same message in **{n} channels** within a minute and a half{}.",
        ev.author.id,
        scam.as_ref().map(|s| format!(", with {s}")).unwrap_or_default()
    )];
    if !sample.trim().is_empty() {
        lines.push(format!("> {}", sample.replace('\n', " ")));
    }
    let mut done =
        vec!["removed those messages".to_string(), "will remove anything new it posts for 24 hours".to_string()];
    if timed {
        done.push("timed it out for 24 hours".into());
    }
    if !taken.is_empty() {
        done.push(format!("took {} with dangerous permissions", crate::card::count(taken.len() as i64, "role")));
    }
    lines.push(format!("**I** {}.", join(&done)));
    if let Some(why) = cant {
        lines.push(format!("I couldn't lock the account itself: {why}."));
    }
    if is_owner {
        lines.push("**The owner's account is the one posting.** If the owner didn't do this: lock the server with `/lockdown on`, reach the owner another way so they can change their password, log out all devices and turn on two-factor login, and report it at <https://dis.gd/hacked>. If channels or roles get deleted, `/backup restore` brings them back.".into());
    }
    let mut card = Card::new(Area::Moderation).title("🚨 This account looks hacked").line(lines.join("\n"));
    if !is_owner {
        card = card
            .button(format!("hk:safe:{}", ev.author.id), "It's safe, undo", ButtonStyle::Good)
            .button(format!("hk:kick:{}", ev.author.id), "Kick", ButtonStyle::Plain)
            .button(format!("hk:ban:{}", ev.author.id), "Ban", ButtonStyle::Danger);
    } else {
        card = card.button(format!("hk:safe:{}", ev.author.id), "It's the owner, stop removing", ButtonStyle::Plain);
    }
    // the channel is warned not to click; staff get the details in the log, or right there when there is no log
    match crate::logs::to_log(settings, &ev.guild, "shield", card.clone()) {
        Some(log) => out.extend([Action::Send { channel: ev.place.channel.clone(), card: warning, ping: Vec::new(), roles: Vec::new() }, log]),
        None => out.push(Action::Send { channel: ev.place.channel.clone(), card: card.line("-# Don't open links or files this account sent. Pick a log channel on the dashboard (Moderation > Logs) to get alerts like this there instead."), ping: Vec::new(), roles: Vec::new() }),
    }
    // the member, for when they get their account back
    out.push(Action::Dm { user: ev.author.id.clone(), card: Card::new(Area::Moderation).title("Your account may be hacked").line(format!(
        "Your account posted the same message in {n} channels of **{}** within a minute, which is what stolen accounts do, so its messages were removed{}.\n\nIf that wasn't you: change your Discord password (this logs out everyone else), turn on two-factor login, check **Settings > Devices** and **Authorized Apps**, and don't run any file or \"verification\" someone sent you. Then tell the server's staff so they can undo the lock.",
        server, if timed || !taken.is_empty() { " and it was locked until staff check" } else { "" })), or_in: None });
    out
}
fn join(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// The buttons on the staff alert: `hk:safe|kick|ban:<member>`.
pub fn button(db: &Db, ev: &ButtonEvent, rest: &str) -> Vec<Action> {
    let (what, user) = rest.split_once(':').unwrap_or((rest, ""));
    let perm = match what {
        "ban" => BAN,
        "kick" => KICK,
        _ => TIMEOUT,
    };
    if !perms::allowed(db, &ev.guild, &ev.member, perm) {
        return vec![Action::Reply {
            card: Card::new(Area::Moderation)
                .line(format!("You don't have permission for that (`{}`).", perm.key))
                .private(),
        }];
    }
    let data = Data { db, guild: &ev.guild, module: MODULE };
    let key = format!("hacked:{user}");
    let held: Value = data.get(&key).unwrap_or(Value::Null);
    data.delete(&key);
    let by = &ev.member.id;
    let (mut out, said) = match what {
        "safe" => {
            let mut out = Vec::new();
            if held["timed"] == true {
                out.push(Action::Timeout {
                    user: user.into(),
                    until_ms: None,
                    reason: format!("Account checked by staff ({by})"),
                    case: 0,
                });
            }
            let back: Vec<String> = held["roles"]
                .as_array()
                .map(|a| a.iter().filter_map(|r| r.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let n = back.len();
            if n > 0 {
                out.push(Action::Roles {
                    user: user.into(),
                    add: back,
                    remove: Vec::new(),
                    reason: format!("Account checked by staff ({by})"),
                });
            }
            (
                out,
                format!(
                    "✅ <@{by}> marked <@{user}>'s account as safe{}.",
                    if n > 0 || held["timed"] == true {
                        ": the timeout is lifted and their roles are back"
                    } else {
                        ""
                    }
                ),
            )
        }
        "kick" => (
            vec![Action::Kick { user: user.into(), reason: format!("Hacked account (kicked by {by})"), case: 0 }],
            format!("👢 <@{by}> kicked <@{user}>. They can rejoin with an invite once their account is safe."),
        ),
        _ => (
            vec![Action::Ban {
                user: user.into(),
                reason: format!("Hacked account (banned by {by})"),
                delete_days: 1,
                case: 0,
            }],
            format!("🔨 <@{by}> banned <@{user}> and removed their messages from the last day."),
        ),
    };
    out.insert(0, Action::Update { card: Card::new(Area::Moderation).title("🚨 Hacked account").line(said) });
    out
}

/// Anti-nuke saw the server owner's account delete, ban or kick a lot at once. Nothing can stop the owner, so staff
/// are told what to do in case the account was stolen.
pub fn owner_nuke_card(owner: &str, count: usize, seconds: i64) -> Card {
    Card::new(Area::Moderation).title("🚨 The owner's account is deleting fast").line(format!(
        "<@{owner}> made **{count}** destructive changes (deleting channels or roles, banning or kicking) within {seconds}s.\nIf the owner isn't doing this, their account may be hacked. Discord doesn't let any bot stop the server owner, so: reach the owner another way so they can change their password and log out all devices, report it at <https://dis.gd/hacked>, and once it's safe use `/backup restore` to bring back deleted channels and roles."
    ))
}
