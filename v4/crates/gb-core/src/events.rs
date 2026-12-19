//! Events calendar: staff post an event (title, when in plain words, details), members answer Going / Maybe /
//! Can't, everyone going gets a reminder before it starts, and `/events list` shows what's coming.
//! Data: `n`, `e:<n>` {title, details, at, channel, by, message, going, maybe, no, reminded, started}.

use crate::bot::{CommandSpec, Sub};
use crate::perms::{self, Level, Perm};
use crate::settings::Fallback;
use crate::store::Data;
use crate::{
    Action, Area, ButtonEvent, ButtonStyle, Card, CommandEvent, Db, Def, Field, FieldKind, FormEvent, Kind, Settings,
};
use serde_json::{json, Value};

pub const MODULE: &str = "events";
pub const MANAGE: Perm = Perm { key: "events.manage", level: Level::Moderator(None) };
pub static SETTINGS: &[Def] = &[
    Def {
        key: "channel",
        label: "Where new events are posted (empty = where the command is used)",
        kind: Kind::Channel,
        default: Fallback::None,
    },
    Def {
        key: "remindMinutes",
        label: "Minutes before an event that everyone going is reminded (0 = only when it starts)",
        kind: Kind::Number { min: 0, max: 1440 },
        default: Fallback::Int(15),
    },
];
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "events",
    about: "The server's events calendar",
    module: MODULE,
    options: &[],
    subs: &[
        Sub { name: "list", about: "What's coming up", options: &[] },
        Sub { name: "create", about: "(Staff) Post a new event (opens a form)", options: &[] },
        Sub { name: "mine", about: "Events you said you're going to", options: &[] },
    ],
}];
const ANSWERS: [(&str, &str, &str); 3] = [("going", "Going", "✅"), ("maybe", "Maybe", "🤔"), ("no", "Can't", "❌")];

fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::General).line(text).private() }]
}
fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max.saturating_sub(1)).collect::<String>())
    }
}
fn ids(v: &Value, k: &str) -> Vec<String> {
    v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}
pub fn event_card(n: i64, e: &Value) -> Card {
    let at = e["at"].as_i64().unwrap_or(0) / 1000;
    let going = ids(e, "going");
    let over = e["started"].as_bool().unwrap_or(false);
    let mut lines = vec![format!("🗓️ <t:{at}:F> (<t:{at}:R>)")];
    if let Some(d) = e["details"].as_str().filter(|d| !d.is_empty()) {
        lines.push(short(d, 1200));
    }
    let shown: Vec<String> = going.iter().take(15).map(|g| format!("<@{g}>")).collect();
    lines.push(format!("**Going ({})** {}{}", going.len(), shown.join(" "), if going.len() > 15 { " …" } else { "" }));
    lines.push(format!("-# 🤔 {} maybe · ❌ {} can't · Event #{n}", ids(e, "maybe").len(), ids(e, "no").len()));
    let mut c = Card::new(Area::General)
        .title(format!("📅 {}", short(e["title"].as_str().unwrap_or("Event"), 200)))
        .line(lines.join("\n"));
    c.accent = Some(if over { 0x95a5a6 } else { 0x57f287 });
    for (key, label, emoji) in ANSWERS {
        c = c.button_full(
            format!("evt:{key}:{n}"),
            label,
            if key == "going" { ButtonStyle::Good } else { ButtonStyle::Plain },
            Some(emoji.into()),
            over,
        );
    }
    c
}

pub struct Events<'a> {
    pub db: &'a Db,
    pub settings: &'a Settings,
    pub guild: &'a str,
}
impl Events<'_> {
    fn data(&self) -> Data<'_> {
        Data { db: self.db, guild: self.guild, module: MODULE }
    }
    fn upcoming(&self, now: i64) -> Vec<(i64, Value)> {
        let mut list: Vec<(i64, Value)> = self
            .data()
            .list("e:")
            .into_iter()
            .filter_map(|(k, v)| Some((k[2..].parse().ok()?, v)))
            .filter(|(_, v)| v["at"].as_i64().unwrap_or(0) + 3 * 3_600_000 > now)
            .collect();
        list.sort_by_key(|(_, v)| v["at"].as_i64().unwrap_or(0));
        list
    }
    pub fn command(&self, ev: &CommandEvent) -> Vec<Action> {
        match ev.sub.as_deref().unwrap_or("list") {
            "create" => {
                if !perms::allowed(self.db, self.guild, &ev.member, MANAGE) {
                    return private("Only staff can post events (`events.manage`).");
                }
                let channel =
                    self.settings.text(self.guild, MODULE, "channel").unwrap_or_else(|| ev.place.channel.clone());
                vec![Action::Form {
                    id: "evt:new".into(),
                    title: "New event".into(),
                    fields: vec![
                        Field {
                            id: "title".into(),
                            label: "What's happening".into(),
                            required: true,
                            max: 200,
                            placeholder: Some("Movie night".into()),
                            ..Default::default()
                        },
                        Field {
                            id: "when".into(),
                            label: "When (your time)".into(),
                            required: true,
                            max: 60,
                            placeholder: Some("friday 8pm, dec 31 11pm, in 3 days".into()),
                            ..Default::default()
                        },
                        Field {
                            id: "details".into(),
                            label: "Details (optional)".into(),
                            long: true,
                            max: 1200,
                            ..Default::default()
                        },
                        Field {
                            id: "channel".into(),
                            label: "Post it in".into(),
                            kind: FieldKind::Channel(vec![0, 5]),
                            required: true,
                            value: Some(channel),
                            ..Default::default()
                        },
                    ],
                }]
            }
            "mine" => {
                let rows: Vec<String> = self
                    .upcoming(ev.at_ms)
                    .into_iter()
                    .filter(|(_, v)| ids(v, "going").contains(&ev.member.id))
                    .map(|(n, v)| {
                        format!(
                            "**{}** · <t:{}:R> · #{n}",
                            short(v["title"].as_str().unwrap_or(""), 60),
                            v["at"].as_i64().unwrap_or(0) / 1000
                        )
                    })
                    .collect();
                private(if rows.is_empty() {
                    "You haven't said you're going to anything coming up.".to_string()
                } else {
                    rows.join("\n")
                })
            }
            _ => {
                let rows: Vec<String> = self
                    .upcoming(ev.at_ms)
                    .into_iter()
                    .take(15)
                    .map(|(n, v)| {
                        let link = match (v["channel"].as_str(), v["message"].as_str()) {
                            (Some(c), Some(m)) => {
                                format!(" · [open](https://discord.com/channels/{}/{c}/{m})", self.guild)
                            }
                            _ => String::new(),
                        };
                        format!(
                            "<t:{}:f> · **{}** · ✅ {}{link} · #{n}",
                            v["at"].as_i64().unwrap_or(0) / 1000,
                            short(v["title"].as_str().unwrap_or(""), 60),
                            ids(&v, "going").len()
                        )
                    })
                    .collect();
                vec![Action::Reply {
                    card: Card::new(Area::General)
                        .title("📅 Coming up")
                        .line(if rows.is_empty() {
                            "Nothing planned yet. Staff can add one with `/events create`.".to_string()
                        } else {
                            rows.join("\n")
                        })
                        .private(),
                }]
            }
        }
    }
    pub fn form(&self, ev: &FormEvent) -> Vec<Action> {
        if !perms::allowed(self.db, self.guild, &ev.member, MANAGE) {
            return private("Only staff can post events (`events.manage`).");
        }
        let v = |k: &str| ev.values.get(k).map(|x| x.trim().to_string()).filter(|x| !x.is_empty());
        let Some(title) = v("title") else { return private("Give the event a name.") };
        let zone = crate::when::zone_for(
            self.db,
            self.settings,
            self.guild,
            &ev.member.id,
            self.settings.int(self.guild, crate::reminders::MODULE, "timezoneOffset"),
        );
        let Ok(at) = crate::when::parse(&v("when").unwrap_or_default(), &zone, ev.at_ms) else {
            return private("I couldn't tell when that is. Try `friday 8pm`, `dec 31 11pm` or `in 3 days`.");
        };
        if at <= ev.at_ms || at > ev.at_ms + 366 * 86_400_000 {
            return private("Pick a time in the next year.");
        }
        let channel = v("channel").unwrap_or_else(|| ev.place.channel.clone());
        let n = self.data().add("n", 1);
        let e = json!({ "title": title, "details": v("details"), "at": at, "channel": channel, "by": ev.member.id, "going": [ev.member.id], "maybe": [], "no": [], "reminded": false, "started": false });
        self.data().set(&format!("e:{n}"), &e);
        let mut out = private(format!("📅 Posted **{}** in <#{channel}> for <t:{}:F>.", short(&title, 100), at / 1000));
        out.push(Action::Post {
            channel,
            card: event_card(n, &e),
            note: format!("evt:{n}"),
            ping: Vec::new(),
            roles: Vec::new(),
        });
        out
    }
    pub fn posted(&self, note: &str, message: &str) {
        let Some(n) = note.strip_prefix("evt:") else { return };
        let key = format!("e:{n}");
        if let Some(mut e) = self.data().get(&key) {
            e["message"] = json!(message);
            self.data().set(&key, &e);
        }
    }
    pub fn press(&self, ev: &ButtonEvent) -> Vec<Action> {
        let p: Vec<&str> = ev.id.split(':').collect();
        let (Some(answer), Some(n)) = (p.get(1).copied(), p.get(2).copied()) else {
            return private("That button is from an older message.");
        };
        let key = format!("e:{n}");
        let Some(mut e) = self.data().get(&key) else { return private("That event was removed.") };
        if e["started"].as_bool().unwrap_or(false) {
            return private("That event already started.");
        }
        let me = ev.member.id.clone();
        let was_in = ids(&e, answer).contains(&me);
        for (k, _, _) in ANSWERS {
            let mut list = ids(&e, k);
            list.retain(|x| *x != me);
            if k == answer && !was_in {
                list.push(me.clone());
            }
            e[k] = json!(list);
        }
        self.data().set(&key, &e);
        vec![Action::Update { card: event_card(n.parse().unwrap_or(0), &e) }]
    }
}

/// Reminders before events and the "starting now" post, in every server.
pub fn due(db: &Db, settings: &Settings, now: i64) -> Vec<(String, Action)> {
    let mut out = Vec::new();
    let all = db.get().data_everywhere(MODULE, "e:").unwrap_or_default();
    for (guild, key, mut e) in all {
        let at = e["at"].as_i64().unwrap_or(i64::MAX);
        let before = settings.int(&guild, MODULE, "remindMinutes") * 60_000;
        let channel = e["channel"].as_str().unwrap_or("").to_string();
        let title = short(e["title"].as_str().unwrap_or("Event"), 100);
        let going = ids(&e, "going");
        let mut changed = false;
        if before > 0 && !e["reminded"].as_bool().unwrap_or(false) && now >= at - before && now < at {
            e["reminded"] = json!(true);
            changed = true;
            for g in going.iter().take(100) {
                out.push((
                    guild.clone(),
                    Action::Dm {
                        user: g.clone(),
                        card: Card::new(Area::General).line(format!("⏰ **{title}** starts <t:{}:R>.", at / 1000)),
                        or_in: None,
                    },
                ));
            }
        }
        if !e["started"].as_bool().unwrap_or(false) && now >= at {
            e["started"] = json!(true);
            changed = true;
            out.push((
                guild.clone(),
                Action::Send {
                    channel: channel.clone(),
                    card: Card::new(Area::General).line(format!("📅 **{title}** is starting now!")),
                    ping: going.iter().take(50).cloned().collect(),
                    roles: Vec::new(),
                },
            ));
            if let Some(m) = e["message"].as_str() {
                let n = key.trim_start_matches("e:").parse().unwrap_or(0);
                out.push((guild.clone(), Action::Edit { channel, message: m.to_string(), card: event_card(n, &e) }));
            }
        }
        // events over a month old are cleared away
        if now > at + 30 * 86_400_000 {
            let _ = db.get().data_delete(&guild, MODULE, &key);
            continue;
        }
        if changed {
            let _ = db.get().data_set(&guild, MODULE, &key, &e);
        }
    }
    out
}
