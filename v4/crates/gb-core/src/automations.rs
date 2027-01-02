//! Your own modules: a server builds small modules of its own, with no code, as rules that read
//! "When this happens, only if these are true, then do these". For example: when someone joins, only if their account
//! is newer than 7 days, then give them the Newcomer role and post a hello in #welcome.
//!
//! Everything a rule can do is on a fixed list, so a rule can never do more than Good Boy already can, and it is
//! checked again each time it runs:
//! - Bots never set off a rule (so rules can't set each other off in a loop).
//! - Roles with powerful permissions, roles an integration manages and @everyone can't be given or taken.
//! - Each rule runs at most `PER_MINUTE` times a minute in a server; a cooldown can slow it more.
//! - Pings only reach the member the rule is about (no @everyone, no role pings).
//!
//! Data: `next` (the last module number), `mod:<n>` (a module), `cd:<module>:<rule>:<who>` (a cooldown),
//! `ran:<module>:<rule>` (when a timed rule last ran).

use crate::bot::{CommandSpec, Directory, Opt, Sub, Takes};
use crate::perms::{self, Level, Perm};
use crate::store::Data;
use crate::{Action, Area, Card, CommandEvent, Db, Member, MessageEvent, Settings};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Mutex;

pub const MODULE: &str = "automations";
pub const MANAGE: Perm = Perm { key: "automations.manage", level: Level::Admin };
pub const MAX_MODULES: usize = 15;
pub const MAX_RULES: usize = 10;
pub const MAX_CHECKS: usize = 5;
pub const MAX_STEPS: usize = 5;
/// Most times one rule may run in a server in a minute.
pub const PER_MINUTE: u32 = 20;
const TEXT_MAX: usize = 1500;
const DANGEROUS: u64 = crate::shield::DANGEROUS;
const DISCORD_EPOCH: i64 = 1_420_070_400_000;

const NAME: Opt = Opt { name: "name", about: "The module's name", takes: Takes::Text, required: true };
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "automation",
    about: "Your own modules, built on the dashboard (staff)",
    module: MODULE,
    options: &[],
    subs: &[
        Sub { name: "list", about: "See this server's own modules", options: &[] },
        Sub { name: "on", about: "Turn one of your modules on", options: &[NAME] },
        Sub { name: "off", about: "Turn one of your modules off", options: &[NAME] },
    ],
}];

/// A field a part of a rule asks for: (key, label, kind). Kinds: text, channel, role, number:min:max, emoji.
type Field = (&'static str, &'static str, &'static str);
/// One thing on a list: (kind, label, the fields it asks for, the events it works with: "" = all).
pub struct Part {
    pub kind: &'static str,
    pub label: &'static str,
    pub fields: &'static [Field],
    /// The events it makes sense for (empty: every event).
    pub works_with: &'static [&'static str],
}
const MSG: &[&str] = &["message"];
const WITH_MEMBER: &[&str] = &["message", "join", "leave", "reaction", "voice_join", "voice_leave"];
const WITH_ROLES: &[&str] = &["message", "join", "voice_join", "voice_leave"];
const WITH_CHANNEL: &[&str] = &["message", "voice_join", "voice_leave"];

/// When: what sets a rule off.
pub const WHEN: &[Part] = &[
    Part { kind: "message", label: "Someone sends a message", fields: &[], works_with: &[] },
    Part { kind: "join", label: "Someone joins the server", fields: &[], works_with: &[] },
    Part { kind: "leave", label: "Someone leaves the server", fields: &[], works_with: &[] },
    Part {
        kind: "reaction",
        label: "Someone reacts with an emoji",
        fields: &[("emoji", "Which emoji (empty: any)", "emoji?")],
        works_with: &[],
    },
    Part {
        kind: "voice_join",
        label: "Someone joins a voice channel",
        fields: &[("channel", "Which voice channel (empty: any)", "channel?")],
        works_with: &[],
    },
    Part {
        kind: "voice_leave",
        label: "Someone leaves a voice channel",
        fields: &[("channel", "Which voice channel (empty: any)", "channel?")],
        works_with: &[],
    },
    Part {
        kind: "every",
        label: "Every few hours",
        fields: &[("hours", "How many hours apart", "number:1:168")],
        works_with: &[],
    },
];
/// Only if: checks that must all be true.
pub const ONLY_IF: &[Part] = &[
    Part { kind: "has_role", label: "They have a role", fields: &[("role", "Role", "role")], works_with: WITH_ROLES },
    Part {
        kind: "lacks_role",
        label: "They don't have a role",
        fields: &[("role", "Role", "role")],
        works_with: WITH_ROLES,
    },
    Part {
        kind: "in_channel",
        label: "It happens in a channel",
        fields: &[("channel", "Channel or category", "channel")],
        works_with: WITH_CHANNEL,
    },
    Part {
        kind: "not_in_channel",
        label: "It doesn't happen in a channel",
        fields: &[("channel", "Channel or category", "channel")],
        works_with: WITH_CHANNEL,
    },
    Part {
        kind: "contains",
        label: "The message contains words",
        fields: &[("text", "Words or phrases, split with commas", "text")],
        works_with: MSG,
    },
    Part {
        kind: "starts_with",
        label: "The message starts with",
        fields: &[("text", "Text", "text")],
        works_with: MSG,
    },
    Part { kind: "is", label: "The message is exactly", fields: &[("text", "Text", "text")], works_with: MSG },
    Part { kind: "has_link", label: "The message has a link", fields: &[], works_with: MSG },
    Part { kind: "has_file", label: "The message has a file or picture", fields: &[], works_with: MSG },
    Part {
        kind: "new_account",
        label: "Their Discord account is new",
        fields: &[("days", "Newer than this many days", "number:1:365")],
        works_with: WITH_MEMBER,
    },
    Part {
        kind: "new_member",
        label: "They joined recently",
        fields: &[("days", "Within this many days", "number:1:365")],
        works_with: WITH_ROLES,
    },
    Part {
        kind: "chance",
        label: "A random chance",
        fields: &[("percent", "Percent of the time", "number:1:99")],
        works_with: &[],
    },
    Part {
        kind: "cooldown",
        label: "Not too often",
        fields: &[("minutes", "At most once every this many minutes (for each member)", "number:1:10080")],
        works_with: &[],
    },
];
/// Then: what the rule does, in order.
pub const THEN: &[Part] = &[
    Part {
        kind: "send",
        label: "Send a message",
        fields: &[("text", "The message", "text"), ("channel", "Where (empty: the same channel)", "channel?")],
        works_with: &[],
    },
    Part {
        kind: "dm",
        label: "Send them a private message",
        fields: &[("text", "The message", "text")],
        works_with: WITH_MEMBER,
    },
    Part { kind: "give_role", label: "Give them a role", fields: &[("role", "Role", "role")], works_with: WITH_MEMBER },
    Part { kind: "take_role", label: "Take a role away", fields: &[("role", "Role", "role")], works_with: WITH_MEMBER },
    Part { kind: "react", label: "React to the message", fields: &[("emoji", "Emoji", "emoji")], works_with: MSG },
    Part { kind: "delete", label: "Delete the message", fields: &[], works_with: MSG },
    Part {
        kind: "timeout",
        label: "Time them out",
        fields: &[("minutes", "Minutes", "number:1:1440")],
        works_with: &["message", "reaction", "voice_join", "voice_leave"],
    },
    Part {
        kind: "coins",
        label: "Give or take coins",
        fields: &[("amount", "Coins (a minus number takes them)", "number:-1000000:1000000")],
        works_with: WITH_MEMBER,
    },
];
/// Words a message can use: {user} the member's name, {mention} a ping to them, {server}, {channel}, {message}.
pub const WORDS: &[(&str, &str)] = &[
    ("{user}", "their name"),
    ("{mention}", "pings them"),
    ("{server}", "the server's name"),
    ("{channel}", "the channel"),
    ("{message}", "what they wrote"),
];

/// Everything the dashboard's builder needs to show its lists.
pub fn catalog() -> Value {
    let list = |parts: &[Part]| -> Value {
        parts
            .iter()
            .map(|p| {
                json!({
                    "kind": p.kind,
                    "label": p.label,
                    "worksWith": p.works_with,
                    "fields": p.fields.iter().map(|(k, l, t)| {
                        let optional = t.ends_with('?');
                        let t = t.trim_end_matches('?');
                        let mut f = json!({ "key": k, "label": l, "optional": optional });
                        if let Some(r) = t.strip_prefix("number:") {
                            let (lo, hi) = r.split_once(':').unwrap_or(("0", "0"));
                            f["type"] = json!("number");
                            f["min"] = json!(lo.parse::<i64>().unwrap_or(0));
                            f["max"] = json!(hi.parse::<i64>().unwrap_or(0));
                        } else {
                            f["type"] = json!(t);
                        }
                        f
                    }).collect::<Vec<_>>(),
                })
            })
            .collect()
    };
    json!({
        "when": list(WHEN),
        "onlyIf": list(ONLY_IF),
        "then": list(THEN),
        "words": WORDS.iter().map(|(w, m)| json!({ "word": w, "means": m })).collect::<Vec<_>>(),
        "limits": { "modules": MAX_MODULES, "rules": MAX_RULES, "checks": MAX_CHECKS, "steps": MAX_STEPS, "perMinute": PER_MINUTE },
    })
}

fn find(parts: &'static [Part], kind: &str) -> Option<&'static Part> {
    parts.iter().find(|p| p.kind == kind)
}
fn is_id(s: &str) -> bool {
    (15..=21).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit())
}
fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}
/// One part of a rule, checked and cleaned: only the fields its kind asks for, each the right shape.
fn clean_part(
    parts: &'static [Part],
    v: &Value,
    event: &str,
    what: &str,
    guild: &str,
    dir: &Directory,
) -> Result<Value, String> {
    let kind = v["kind"].as_str().unwrap_or("");
    let Some(p) = find(parts, kind) else { return Err(format!("Pick what the {what} should be.")) };
    if !p.works_with.is_empty() && !p.works_with.contains(&event) {
        let e = find(WHEN, event).map(|w| w.label.to_lowercase()).unwrap_or_default();
        return Err(format!("\"{}\" doesn't work with \"{e}\".", p.label));
    }
    let mut out = Map::new();
    out.insert("kind".into(), json!(kind));
    for (key, label, t) in p.fields {
        let optional = t.ends_with('?');
        let t = t.trim_end_matches('?');
        let raw = match &v[*key] {
            Value::String(s) => s.trim().to_string(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        if raw.is_empty() {
            if optional {
                continue;
            }
            return Err(format!("Fill in \"{label}\" for \"{}\".", p.label));
        }
        let value = if let Some(r) = t.strip_prefix("number:") {
            let (lo, hi) = r.split_once(':').unwrap_or(("0", "0"));
            let (lo, hi) = (lo.parse::<i64>().unwrap_or(0), hi.parse::<i64>().unwrap_or(0));
            let n: i64 = raw.parse().map_err(|_| format!("\"{label}\" must be a whole number."))?;
            if n < lo || n > hi || n == 0 {
                return Err(format!("\"{label}\" must be from {lo} to {hi}, and not 0."));
            }
            json!(n)
        } else {
            match t {
                "channel" => {
                    let id = raw.trim_start_matches("<#").trim_end_matches('>');
                    if !is_id(id) {
                        return Err(format!("Pick a channel for \"{}\".", p.label));
                    }
                    json!(id)
                }
                "role" => {
                    let id = raw.trim_start_matches("<@&").trim_end_matches('>');
                    if !is_id(id) {
                        return Err(format!("Pick a role for \"{}\".", p.label));
                    }
                    if id == guild {
                        return Err("@everyone can't be given or taken.".into());
                    }
                    if matches!(kind, "give_role" | "take_role") {
                        if let Some(f) = dir.role(guild, id) {
                            if f.managed {
                                return Err(format!("**{}** is managed by an integration.", f.name));
                            }
                            if f.perms & DANGEROUS != 0 {
                                return Err(format!(
                                    "**{}** has powerful permissions, so a rule can't hand it out or take it.",
                                    f.name
                                ));
                            }
                        }
                    }
                    json!(id)
                }
                "emoji" => json!(clip(&raw, 80)),
                _ => json!(clip(&raw, TEXT_MAX)),
            }
        };
        out.insert((*key).into(), value);
    }
    Ok(Value::Object(out))
}
/// A module from the builder, checked: Err says what to fix.
pub fn clean(v: &Value, guild: &str, dir: &Directory) -> Result<Value, String> {
    let name = clip(v["name"].as_str().unwrap_or("").trim(), 40);
    if name.is_empty() {
        return Err("Give the module a name.".into());
    }
    let rules = v["rules"].as_array().cloned().unwrap_or_default();
    if rules.is_empty() {
        return Err("Add at least one rule.".into());
    }
    if rules.len() > MAX_RULES {
        return Err(format!("A module can have up to {MAX_RULES} rules."));
    }
    let mut out = Vec::new();
    for (i, r) in rules.iter().enumerate() {
        let n = i + 1;
        let when = clean_part(WHEN, &r["when"], "", "event", guild, dir).map_err(|e| format!("Rule {n}: {e}"))?;
        let event = when["kind"].as_str().unwrap_or("").to_string();
        let only = r["onlyIf"].as_array().cloned().unwrap_or_default();
        let then = r["then"].as_array().cloned().unwrap_or_default();
        if only.len() > MAX_CHECKS {
            return Err(format!("Rule {n}: up to {MAX_CHECKS} checks."));
        }
        if then.is_empty() {
            return Err(format!("Rule {n}: add something for it to do."));
        }
        if then.len() > MAX_STEPS {
            return Err(format!("Rule {n}: up to {MAX_STEPS} things to do."));
        }
        let only: Vec<Value> = only
            .iter()
            .map(|c| clean_part(ONLY_IF, c, &event, "check", guild, dir))
            .collect::<Result<_, _>>()
            .map_err(|e| format!("Rule {n}: {e}"))?;
        let then: Vec<Value> = then
            .iter()
            .map(|c| clean_part(THEN, c, &event, "step", guild, dir))
            .collect::<Result<_, _>>()
            .map_err(|e| format!("Rule {n}: {e}"))?;
        if event == "every" && then.iter().any(|s| s["kind"] == "send" && s["channel"].is_null()) {
            return Err(format!(
                "Rule {n}: a timed rule has no channel of its own, so pick where to send the message."
            ));
        }
        if event == "reaction" && then.iter().any(|s| s["kind"] == "send" && s["channel"].is_null()) {
            return Err(format!("Rule {n}: pick where to send the message."));
        }
        out.push(json!({ "when": when, "onlyIf": only, "then": then }));
    }
    let emoji = clip(v["emoji"].as_str().unwrap_or("🧩").trim(), 16);
    Ok(
        json!({ "name": name, "emoji": if emoji.is_empty() { "🧩".to_string() } else { emoji }, "on": v["on"].as_bool().unwrap_or(true), "rules": out }),
    )
}

/// What happened, as a rule sees it.
#[derive(Default)]
pub struct Happened<'e> {
    pub event: &'static str,
    pub member: Option<&'e Member>,
    /// Only an id is known for reactions.
    pub user: Option<&'e str>,
    pub channel: Option<&'e str>,
    pub base: Option<&'e str>,
    pub category: Option<&'e str>,
    pub message: Option<&'e MessageEvent>,
    pub emoji: Option<&'e str>,
    pub at: i64,
}
impl Happened<'_> {
    fn who(&self) -> Option<&str> {
        self.member.map(|m| m.id.as_str()).or(self.user)
    }
}

/// Rules run this minute: "server:module:rule" to (minute, count).
static RUNS: Mutex<Option<HashMap<String, (i64, u32)>>> = Mutex::new(None);
fn may_run(key: &str, now: i64) -> bool {
    let minute = now / 60_000;
    let mut g = RUNS.lock().unwrap();
    let map = g.get_or_insert_with(HashMap::new);
    if map.len() > 5000 {
        map.retain(|_, (m, _)| *m == minute);
    }
    let e = map.entry(key.to_string()).or_insert((minute, 0));
    if e.0 != minute {
        *e = (minute, 0);
    }
    if e.1 >= PER_MINUTE {
        return false;
    }
    e.1 += 1;
    true
}

pub struct Automations<'a> {
    pub db: &'a Db,
    pub settings: &'a Settings,
    pub dir: &'a Directory,
    pub guild: &'a str,
    pub guild_name: &'a str,
    pub money_on: bool,
    pub roll: &'a mut dyn FnMut(i64, i64) -> i64,
}
fn data<'a>(db: &'a Db, guild: &'a str) -> Data<'a> {
    Data { db, guild, module: MODULE }
}
/// The server's own modules: (number, module).
pub fn modules(db: &Db, guild: &str) -> Vec<(i64, Value)> {
    let mut all: Vec<(i64, Value)> = data(db, guild)
        .list("mod:")
        .into_iter()
        .filter_map(|(k, v)| k.strip_prefix("mod:").and_then(|n| n.parse().ok()).map(|n| (n, v)))
        .collect();
    all.sort_by_key(|(n, _)| *n);
    all
}
/// Keeps a module from the builder (a new one when `id` is None). Returns its number.
pub fn save(
    db: &Db,
    guild: &str,
    dir: &Directory,
    id: Option<i64>,
    module: &Value,
    by: &str,
    now: i64,
) -> Result<i64, String> {
    let mut m = clean(module, guild, dir)?;
    let d = data(db, guild);
    let have = modules(db, guild);
    if have.iter().any(|(n, v)| {
        Some(*n) != id && v["name"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(m["name"].as_str().unwrap_or("")))
    }) {
        return Err("Another module already has that name.".into());
    }
    let n = match id {
        Some(n) => {
            if d.get(&format!("mod:{n}")).is_none() {
                return Err("That module is gone. It may have been deleted.".into());
            }
            n
        }
        None => {
            if have.len() >= MAX_MODULES {
                return Err(format!("A server can have up to {MAX_MODULES} of its own modules. Delete one first."));
            }
            d.next("next")
        }
    };
    m["id"] = json!(n);
    m["by"] = json!(by);
    m["at"] = json!(now);
    d.set(&format!("mod:{n}"), &m);
    Ok(n)
}
pub fn delete(db: &Db, guild: &str, id: i64) -> Result<(), String> {
    let d = data(db, guild);
    if d.get(&format!("mod:{id}")).is_none() {
        return Err("That module is already gone.".into());
    }
    d.delete(&format!("mod:{id}"));
    for (k, _) in d.list(&format!("cd:{id}:")) {
        d.delete(&k);
    }
    for (k, _) in d.list(&format!("ran:{id}:")) {
        d.delete(&k);
    }
    Ok(())
}
pub fn set_on(db: &Db, guild: &str, id: i64, on: bool) -> Result<String, String> {
    let d = data(db, guild);
    let Some(mut m) = d.get(&format!("mod:{id}")) else { return Err("That module is gone.".into()) };
    m["on"] = json!(on);
    d.set(&format!("mod:{id}"), &m);
    Ok(m["name"].as_str().unwrap_or("").to_string())
}

impl Automations<'_> {
    /// Runs every rule that this sets off.
    pub fn run(&mut self, h: &Happened) -> Vec<Action> {
        if h.member.is_some_and(|m| m.bot) || h.who().is_some_and(|w| self.dir.me().as_deref() == Some(w)) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (id, m) in modules(self.db, self.guild) {
            if m["on"].as_bool() == Some(false) {
                continue;
            }
            for (i, r) in m["rules"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                if r["when"]["kind"].as_str() != Some(h.event) || !self.when_fits(&r["when"], h) {
                    continue;
                }
                if !r["onlyIf"].as_array().is_none_or(|c| c.iter().all(|c| self.check(c, h, id, i))) {
                    continue;
                }
                if !may_run(&format!("{}:{id}:{i}", self.guild), h.at) {
                    continue;
                }
                // a cooldown counts from when the rule actually ran
                if r["onlyIf"].as_array().into_iter().flatten().any(|c| c["kind"] == "cooldown") {
                    data(self.db, self.guild).set(&format!("cd:{id}:{i}:{}", h.who().unwrap_or("-")), &json!(h.at));
                }
                for s in r["then"].as_array().into_iter().flatten() {
                    out.extend(self.step(s, h));
                }
            }
        }
        out
    }
    fn when_fits(&self, w: &Value, h: &Happened) -> bool {
        match h.event {
            "reaction" => w["emoji"].as_str().is_none_or(|e| h.emoji.is_some_and(|x| same_emoji(e, x))),
            "voice_join" | "voice_leave" => w["channel"].as_str().is_none_or(|c| h.channel == Some(c)),
            _ => true,
        }
    }
    fn check(&mut self, c: &Value, h: &Happened, id: i64, rule: usize) -> bool {
        let text = h.message.map(|m| m.text.to_lowercase()).unwrap_or_default();
        let want = c["text"].as_str().unwrap_or("").to_lowercase();
        let n = c["days"].as_i64().or(c["percent"].as_i64()).or(c["minutes"].as_i64()).unwrap_or(0);
        let place = |ch: &str| [h.channel, h.base, h.category].contains(&Some(ch));
        match c["kind"].as_str().unwrap_or("") {
            "has_role" => h.member.is_some_and(|m| m.roles.iter().any(|r| c["role"] == r.as_str())),
            "lacks_role" => h.member.is_some_and(|m| !m.roles.iter().any(|r| c["role"] == r.as_str())),
            "in_channel" => c["channel"].as_str().is_some_and(place),
            "not_in_channel" => c["channel"].as_str().is_some_and(|ch| !place(ch)),
            "contains" => want.split(',').map(str::trim).filter(|w| !w.is_empty()).any(|w| has_words(&text, w)),
            "starts_with" => !want.is_empty() && text.trim_start().starts_with(want.trim()),
            "is" => !want.is_empty() && text.trim() == want.trim(),
            "has_link" => text.contains("http://") || text.contains("https://") || text.contains("discord.gg/"),
            "has_file" => h.message.is_some_and(|m| !m.files.is_empty()),
            "new_account" => h.who().and_then(created).is_some_and(|made| h.at - made < n * 86_400_000),
            "new_member" => h.member.and_then(|m| m.joined_at).is_some_and(|j| h.at - j < n * 86_400_000),
            "chance" => (self.roll)(1, 100) <= n,
            "cooldown" => {
                let last = data(self.db, self.guild)
                    .get(&format!("cd:{id}:{rule}:{}", h.who().unwrap_or("-")))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                h.at - last >= n * 60_000
            }
            _ => false,
        }
    }
    fn fill(&self, text: &str, h: &Happened) -> String {
        let who = h.who().unwrap_or("");
        let name = h.member.map(|m| m.name.as_str()).filter(|n| !n.is_empty()).unwrap_or("someone");
        let msg = h.message.map(|m| clip(&m.text, 500)).unwrap_or_default();
        let msg = msg.replace("@everyone", "@\u{200b}everyone").replace("@here", "@\u{200b}here");
        let channel = h.channel.map(|c| format!("<#{c}>")).unwrap_or_default();
        let mention = if who.is_empty() { name.to_string() } else { format!("<@{who}>") };
        clip(
            &text
                .replace("{user}", name)
                .replace("{mention}", &mention)
                .replace("{server}", self.guild_name)
                .replace("{channel}", &channel)
                .replace("{message}", &msg),
            1900,
        )
    }
    fn step(&mut self, s: &Value, h: &Happened) -> Vec<Action> {
        let who = h.who().map(str::to_string);
        let text = s["text"].as_str().map(|t| self.fill(t, h)).unwrap_or_default();
        let reason = "Your own module (Automations)".to_string();
        match s["kind"].as_str().unwrap_or("") {
            "send" => {
                let channel = s["channel"].as_str().or(h.channel).unwrap_or("");
                if channel.is_empty() || text.trim().is_empty() {
                    return Vec::new();
                }
                vec![Action::SendText {
                    channel: channel.into(),
                    text,
                    ping: who.into_iter().collect(),
                    roles: Vec::new(),
                    video_from: None,
                    note: None,
                }]
            }
            "dm" => match who {
                Some(u) if !text.trim().is_empty() => vec![Action::Dm {
                    user: u,
                    card: Card::new(Area::General).own_words().line(text).line(format!("-# From {}", self.guild_name)),
                    or_in: None,
                }],
                _ => Vec::new(),
            },
            kind @ ("give_role" | "take_role") => {
                let (Some(u), Some(role)) = (who, s["role"].as_str()) else { return Vec::new() };
                // checked again now: the role may have been given powers since the rule was saved
                if role == self.guild
                    || self.dir.role(self.guild, role).is_some_and(|f| f.managed || f.perms & DANGEROUS != 0)
                {
                    return Vec::new();
                }
                let (add, remove) = if kind == "give_role" {
                    (vec![role.to_string()], vec![])
                } else {
                    (vec![], vec![role.to_string()])
                };
                vec![Action::Roles { user: u, add, remove, reason }]
            }
            "react" => match (h.message, s["emoji"].as_str()) {
                (Some(m), Some(e)) => {
                    vec![Action::React {
                        channel: m.place.channel.clone(),
                        message: m.id.clone(),
                        emoji: e.to_string(),
                    }]
                }
                _ => Vec::new(),
            },
            "delete" => match h.message {
                Some(m) => vec![Action::Delete { channel: m.place.channel.clone(), message: m.id.clone() }],
                None => Vec::new(),
            },
            "timeout" => match who {
                Some(u) => vec![Action::Timeout {
                    user: u,
                    until_ms: Some(h.at + s["minutes"].as_i64().unwrap_or(1).clamp(1, 1440) * 60_000),
                    reason,
                    case: 0,
                }],
                None => Vec::new(),
            },
            "coins" => {
                let (Some(u), true) = (who, self.money_on) else { return Vec::new() };
                let amount = s["amount"].as_i64().unwrap_or(0);
                let start = self.settings.int(self.guild, crate::money::MODULE, "startingCoins");
                let store = self.db.get();
                let _ = store.wallet(self.guild, &u, h.member.map(|m| m.name.as_str()), start);
                if amount > 0 {
                    let _ = store.credit(self.guild, &u, amount, "your own module");
                } else if amount < 0 {
                    // takes what they have, up to the amount
                    let have = store.wallet(self.guild, &u, None, start).map(|w| w.coins).unwrap_or(0);
                    let take = (-amount).min(have);
                    if take > 0 {
                        let _ = store.debit(self.guild, &u, take, "your own module");
                    }
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
    /// Timed rules that are due.
    pub fn due(&mut self, now: i64) -> Vec<Action> {
        let mut out = Vec::new();
        for (id, m) in modules(self.db, self.guild) {
            if m["on"].as_bool() == Some(false) {
                continue;
            }
            for (i, r) in m["rules"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                if r["when"]["kind"] != "every" {
                    continue;
                }
                let every = r["when"]["hours"].as_i64().unwrap_or(24).clamp(1, 168) * 3_600_000;
                let key = format!("ran:{id}:{i}");
                let d = data(self.db, self.guild);
                let Some(last) = d.get(&key).and_then(|v| v.as_i64()) else {
                    // the first time a timed rule is seen, its clock starts
                    d.set(&key, &json!(now));
                    continue;
                };
                if now - last < every {
                    continue;
                }
                d.set(&key, &json!(now));
                let h = Happened { event: "every", at: now, ..Default::default() };
                if r["onlyIf"].as_array().is_none_or(|c| c.iter().all(|c| self.check(c, &h, id, i))) {
                    for s in r["then"].as_array().into_iter().flatten() {
                        out.extend(self.step(s, &h));
                    }
                }
            }
        }
        out
    }
}
fn same_emoji(want: &str, got: &str) -> bool {
    // "<:paw:123>", "<a:paw:123>", "paw:123", ":paw:" and "🐾" all come down to the emoji's id or the emoji itself
    let parts = |s: &str| -> (String, String) {
        let t = s.trim().trim_start_matches('<').trim_end_matches('>').trim_start_matches("a:").trim_matches(':');
        match t.rsplit_once(':') {
            Some((name, id)) => (name.to_lowercase(), id.to_string()),
            None => (t.to_lowercase(), t.to_string()),
        }
    };
    let (wn, wi) = parts(want);
    let (gn, gi) = parts(got);
    wi == gi || wn == gn
}
/// Whole words or a phrase in the text (so "hi" doesn't match "this").
fn has_words(text: &str, want: &str) -> bool {
    let mut from = 0;
    while let Some(i) = text[from..].find(want) {
        let at = from + i;
        let before = text[..at].chars().next_back();
        let after = text[at + want.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        if edge(before) && edge(after) {
            return true;
        }
        from = at + want.len().max(1);
        if from >= text.len() {
            break;
        }
    }
    false
}
/// When a Discord account was made, from its id.
fn created(id: &str) -> Option<i64> {
    id.parse::<u64>().ok().map(|n| (n >> 22) as i64 + DISCORD_EPOCH)
}

fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::General).line(text).private() }]
}
/// `/automation list|on|off`.
pub fn command(db: &Db, ev: &CommandEvent) -> Vec<Action> {
    if !perms::allowed(db, &ev.guild, &ev.member, MANAGE) {
        return private("You don't have permission for that (`automations.manage`).");
    }
    let all = modules(db, &ev.guild);
    match ev.sub.as_deref().unwrap_or("list") {
        "list" => {
            let mut card = Card::new(Area::General).title("Your own modules");
            if all.is_empty() {
                card = card.line("This server hasn't built any modules yet. Build one on the dashboard's **Build** page: pick what sets it off, what has to be true, and what it does.");
            }
            for (_, m) in &all {
                let rules = m["rules"].as_array().map(|r| r.len()).unwrap_or(0);
                card = card.line(format!(
                    "{} **{}** · {} · {}",
                    m["emoji"].as_str().unwrap_or("🧩"),
                    m["name"].as_str().unwrap_or(""),
                    if m["on"].as_bool() == Some(false) { "Off" } else { "On" },
                    crate::card::count(rules as i64, "rule")
                ));
            }
            vec![Action::Reply { card: card.private() }]
        }
        sub @ ("on" | "off") => {
            let name = ev.args.get("name").map(|n| n.trim().to_lowercase()).unwrap_or_default();
            let Some((id, _)) = all.iter().find(|(_, m)| m["name"].as_str().is_some_and(|x| x.to_lowercase() == name))
            else {
                return private("There's no module by that name. `/automation list` shows them.");
            };
            match set_on(db, &ev.guild, *id, sub == "on") {
                Ok(n) => private(format!("**{n}** is {} now.", if sub == "on" { "on" } else { "off" })),
                Err(e) => private(e),
            }
        }
        _ => Vec::new(),
    }
}
