//! Good Boy 3's dead chat ping: when a chosen channel has been quiet for a while, the bot pings a role with a
//! conversation starter, at most once per quiet spell and never more often than the cooldown. Members opt in with
//! a "Ping me" button. Only message times are used, never what messages say.

use crate::bot::{CommandSpec, Directory};
use crate::perms::{self, Level, Perm};
use crate::roles::grant_problem;
use crate::settings::Fallback;
use crate::store::Data;
use crate::{
    Action, Area, ButtonEvent, ButtonStyle, Card, CommandEvent, Db, Def, Field, FieldKind, FormEvent, Kind,
    MessageEvent, Settings,
};
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub const MODULE: &str = "deadchat";
pub const MANAGE: Perm = Perm { key: "deadchat.manage", level: Level::Admin };
pub const ROLE_NAME: &str = "deadchat";
const MIN: i64 = 60_000;
const SAVE_EVERY: i64 = 30_000;
#[rustfmt::skip]
pub static SETTINGS: &[Def] = &[
    Def { key: "enabled", label: "Dead chat ping on", kind: Kind::Toggle, default: Fallback::Bool(true) },
    Def { key: "channel", label: "Channel to watch", kind: Kind::Channel, default: Fallback::None },
    Def {
        key: "role",
        label: "Role to ping",
        kind: Kind::Role,
        default: Fallback::None,
    },
    Def {
        key: "quietMinutes",
        label: "Ping after this many quiet minutes",
        kind: Kind::Number { min: 10, max: 10080 },
        default: Fallback::Int(60),
    },
    Def {
        key: "cooldownMinutes",
        label: "At most one ping every N minutes",
        kind: Kind::Number { min: 30, max: 10080 },
        default: Fallback::Int(240),
    },
    Def {
        key: "starters",
        label: "Your own conversation starters",
        kind: Kind::List,
        default: Fallback::None,
    },
    Def {
        key: "topics",
        label: "Question topics (empty means all)",
        kind: Kind::List,
        default: Fallback::None,
    },
];
/// The built-in questions' topics: (id, what people see).
pub const TOPICS: &[(&str, &str)] = &[
    ("gaming", "Gaming"),
    ("furry", "Furry"),
    ("food", "Food"),
    ("cars", "Cars"),
    ("movies", "Movies and shows"),
    ("anime", "Anime"),
    ("music", "Music"),
    ("animals", "Animals and pets"),
    ("travel", "Travel"),
    ("sports", "Sports"),
    ("hobbies", "Hobbies"),
    ("books", "Books"),
    ("life", "Life and you"),
    ("hypothetical", "What if"),
    ("wyr", "Would you rather"),
    ("nostalgia", "Nostalgia"),
    ("tech", "Tech"),
    ("science", "Science and space"),
    ("work", "School and work"),
    ("seasons", "Holidays and seasons"),
];
const QUESTIONS_TSV: &str = include_str!("../assets/deadchat.tsv");
/// Every built-in question: (topic, question). Made by v4/tools/deadchat/make-questions.py.
pub fn questions() -> &'static [(&'static str, &'static str)] {
    static Q: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    Q.get_or_init(|| {
        QUESTIONS_TSV
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| l.split_once('\t'))
            .collect()
    })
}
/// The `k`th question of a server's own order. Each server goes through every question in its own shuffled order
/// (a new order each time round), so no question comes up twice until all of them have.
fn nth_in_order(guild: &str, round: u64, k: usize, total: usize) -> usize {
    // a shuffle that needs no list: a small keyed Feistel permutation over enough bits for `total`, walking again
    // whenever it lands past the end (so every k below total lands on a different question)
    let mut key = round.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xCBF2_9CE4_8422_2325;
    for b in guild.bytes() {
        key = (key ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3);
    }
    let bits = (usize::BITS - total.max(2).saturating_sub(1).leading_zeros()).max(2);
    let half = bits.div_ceil(2);
    let mask = (1u64 << half) - 1;
    let shuffle = |x: u64| {
        let (mut l, mut r) = (x >> half, x & mask);
        for i in 0..4u64 {
            let f = (r ^ key.rotate_left((i * 16) as u32)).wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
            (l, r) = (r, (l ^ f) & mask);
        }
        (l << half) | r
    };
    let mut x = k as u64 % total.max(1) as u64;
    loop {
        x = shuffle(x);
        if x < total as u64 {
            return x as usize;
        }
    }
}
/// How many of the last questions a server is never asked again, whatever happens to its place in the order.
const RECENT_KEPT: usize = 2000;
/// The fewest other questions asked between two turns of the same one of the server's own starters.
const OWN_GAP: usize = 20;
/// A short, lasting name for a question (the same in every version of the bot).
fn fingerprint(q: &str) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for b in q.trim().to_lowercase().bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3);
    }
    h >> 11 // fits in a JSON number exactly
}
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "deadchat",
    about: "Set up the dead chat ping (opens a form)",
    module: MODULE,
    options: &[],
    subs: &[],
}];
pub const DEFAULT_STARTERS: &[&str] = &[
    "What game have you been playing lately?",
    "Best snack of all time? Wrong answers only.",
    "What is something small that made your week better?",
    "If you could instantly master one skill, what would it be?",
    "Drop the last photo in your camera roll you are allowed to share.",
    "What is a hot take you will defend to the end?",
    "What are you looking forward to this week?",
    "Recommend one song everyone here should hear.",
];

/// Good Boy 3's rule: ping now?
pub fn should_ping(now: i64, last_message: i64, last_ping: i64, quiet: i64, cooldown: i64) -> bool {
    last_message != 0 && now - last_message >= quiet && last_ping < last_message && now - last_ping >= cooldown
}
fn last_seen() -> std::sync::MutexGuard<'static, HashMap<String, i64>> {
    static L: OnceLock<Mutex<HashMap<String, i64>>> = OnceLock::new();
    L.get_or_init(Mutex::default).lock().unwrap_or_else(|p| p.into_inner())
}
fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::General).line(text).private() }]
}
/// The "Another question" button under a ping.
fn another(card: Card) -> Card {
    card.button_with("deadchat:another", "Another question", ButtonStyle::Plain, Some("🎲".into()))
}
fn opt_in(card: Card) -> Card {
    card.button_with("deadchat:toggle", "Ping me when chat dies / stop", ButtonStyle::Plain, Some("🔔".into()))
}

pub struct DeadChat<'a> {
    pub db: &'a Db,
    pub settings: &'a Settings,
    pub dir: &'a Directory,
    pub guild: &'a str,
}
impl DeadChat<'_> {
    fn data(&self) -> Data<'_> {
        Data { db: self.db, guild: self.guild, module: MODULE }
    }
    fn text(&self, k: &str) -> Option<String> {
        self.settings.text(self.guild, MODULE, k).filter(|v| !v.is_empty())
    }
    fn int(&self, k: &str) -> i64 {
        self.settings.int(self.guild, MODULE, k)
    }
    /// `/deadchat`: Good Boy 3's private message, what it is set to, and the button to the form.
    pub fn command(&self, ev: &CommandEvent) -> Vec<Action> {
        if !perms::allowed(self.db, self.guild, &ev.member, MANAGE) {
            return private(format!("You don't have permission for that (`{}`).", MANAGE.key));
        }
        let now = if self.settings.bool(self.guild, MODULE, "enabled") && self.text("channel").is_some() {
            format!(
                "On: <#{}> after **{} min** of quiet, at most every **{} min**{}.",
                self.text("channel").unwrap_or_default(),
                self.int("quietMinutes"),
                self.int("cooldownMinutes"),
                self.text("role").map(|r| format!(", pinging <@&{r}>")).unwrap_or_default()
            )
        } else {
            "Off. Pick a channel, who to ping and how long the chat must be quiet.".into()
        };
        vec![Action::Reply {
            card: Card::new(Area::General)
                .title("Dead chat ping")
                .line(now)
                .line("-# Only you can see this. The button works for 15 minutes.")
                .button_with(
                    format!("deadchat:setup:{}", ev.member.id),
                    "Configure dead chat ping",
                    ButtonStyle::Primary,
                    Some("💬".into()),
                )
                .private(),
        }]
    }
    pub fn press(&self, ev: &ButtonEvent) -> Vec<Action> {
        if let Some(owner) = ev.id.strip_prefix("deadchat:setup:") {
            if owner != ev.member.id {
                return private("That form belongs to someone else. Run the command yourself to get your own.");
            }
            let ch = self.text("channel").unwrap_or_else(|| ev.place.channel.clone());
            return vec![Action::Form {
                id: "deadchat:form".into(),
                title: "Dead chat ping".into(),
                fields: vec![
                    Field {
                        id: "enabled".into(),
                        label: "Turn it on?".into(),
                        kind: FieldKind::Select(vec![("On".into(), "on".into()), ("Off".into(), "off".into())]),
                        required: true,
                        value: Some("on".into()),
                        ..Default::default()
                    },
                    Field {
                        id: "channel".into(),
                        label: "Channel to watch".into(),
                        kind: FieldKind::Channel(vec![0, 5]),
                        required: true,
                        value: Some(ch),
                        ..Default::default()
                    },
                    Field {
                        id: "role".into(),
                        label: "Role to ping (optional)".into(),
                        desc: Some(format!("Leave empty and I'll make a @{ROLE_NAME} role people can opt into")),
                        kind: FieldKind::Role { most: 1 },
                        ..Default::default()
                    },
                    Field {
                        id: "quiet".into(),
                        label: "Quiet for how many minutes?".into(),
                        required: true,
                        max: 5,
                        value: Some(self.int("quietMinutes").to_string()),
                        ..Default::default()
                    },
                    Field {
                        id: "cooldown".into(),
                        label: "At most once every N minutes".into(),
                        required: true,
                        max: 5,
                        value: Some(self.int("cooldownMinutes").to_string()),
                        ..Default::default()
                    },
                ],
            }];
        }
        // "Another question": anyone in the channel can ask for a new one, at most once a minute
        if ev.id == "deadchat:another" {
            let last = self.data().get("anotherAt").and_then(|v| v.as_i64()).unwrap_or(0);
            if ev.at_ms - last < MIN {
                return private("Give the last question a minute first!");
            }
            self.data().set("anotherAt", &json!(ev.at_ms));
            let q = self.next_question();
            return vec![Action::Send {
                channel: ev.place.channel.clone(),
                card: another(
                    Card::new(Area::General).line(format!("🎲 <@{}> asked for another one:\n{q}", ev.member.id)),
                ),
                ping: Vec::new(),
                roles: Vec::new(),
            }];
        }
        // the opt-in button: anyone can press it for themselves
        let Some(role) = self.text("role").filter(|_| self.settings.bool(self.guild, MODULE, "enabled")) else {
            return private("The dead chat ping is not set up right now.");
        };
        if let Some(p) = grant_problem(self.dir, self.guild, &role, None) {
            return private(format!("I can't hand out that role: {p}"));
        }
        let has = ev.member.roles.contains(&role);
        let mut out = private(if has {
            "🔕 You won't be pinged when chat dies any more.".to_string()
        } else {
            format!("🔔 You'll be pinged with <@&{role}> when chat goes quiet. Press the button again to stop.")
        });
        let (add, remove) = if has { (Vec::new(), vec![role]) } else { (vec![role], Vec::new()) };
        out.push(Action::Roles {
            user: ev.member.id.clone(),
            add,
            remove,
            reason: format!("Dead chat ping: opted {}", if has { "out" } else { "in" }),
        });
        out
    }
    pub fn form(&self, ev: &FormEvent) -> Vec<Action> {
        if !perms::allowed(self.db, self.guild, &ev.member, MANAGE) {
            return private(format!("You don't have permission for that (`{}`).", MANAGE.key));
        }
        let v = |k: &str| ev.values.get(k).map(|s| s.trim().to_string()).unwrap_or_default();
        if v("channel").is_empty() {
            return private("Pick a channel to watch.");
        }
        let (Ok(quiet), Ok(cooldown)) = (v("quiet").parse::<i64>(), v("cooldown").parse::<i64>()) else {
            return private("Fill in both numbers.");
        };
        if !(10..=10080).contains(&quiet) {
            return private("**Quiet for how many minutes?** must be at least 10 and at most 10080.");
        }
        if !(30..=10080).contains(&cooldown) {
            return private("**At most once every N minutes** must be at least 30 and at most 10080.");
        }
        let set = |k: &str, val: serde_json::Value| {
            let _ = self.settings.set(self.guild, MODULE, k, &val);
        };
        set("channel", json!(v("channel")));
        set("quietMinutes", json!(quiet));
        set("cooldownMinutes", json!(cooldown));
        let on = v("enabled") != "off";
        set("enabled", json!(on));
        if self.data().get("lastMessageAt").is_none() {
            self.data().set("lastMessageAt", &json!(ev.at_ms));
        }
        let picked = Some(v("role")).filter(|r| !r.is_empty()).or_else(|| {
            self.dir.roles(self.guild).into_iter().find(|r| r.name.to_lowercase() == ROLE_NAME).map(|r| r.id)
        });
        let Some(role) = picked else {
            // no role yet: Good Boy 3 makes a mentionable @deadchat with no permissions, then finishes the setup
            self.data().set("setup", &json!({ "quiet": quiet, "cooldown": cooldown, "on": on }));
            return vec![
                Action::Reply {
                    card: Card::new(Area::General).line(format!("Making the @{ROLE_NAME} role…")).private(),
                },
                Action::CreateRole {
                    name: ROLE_NAME.into(),
                    color: None,
                    hoist: false,
                    below: None,
                    give_to: String::new(),
                    note: "deadchat:role".into(),
                    mentionable: true,
                },
            ];
        };
        if let Some(p) = grant_problem(self.dir, self.guild, &role, Some(&ev.member)) {
            return private(format!("Members can't opt into that role: {p}"));
        }
        set("role", json!(role));
        let mut out = vec![Action::Reply { card: self.done_card(on, &v("channel"), &role, quiet, cooldown) }];
        out.extend(self.panel(on, &v("channel"), &role, quiet));
        out
    }
    fn done_card(&self, on: bool, channel: &str, role: &str, quiet: i64, cooldown: i64) -> Card {
        Card::new(if on { Area::Money } else { Area::General }).title(if on { "💬 Dead chat ping is on" } else { "💬 Dead chat ping is off" })
            .line(format!("Watching <#{channel}>. After **{quiet} min** without a message the bot posts a conversation starter and pings <@&{role}>, at most every **{cooldown} min**. Members opt in with the **Ping me** button I posted there.\nConversation starters can be edited in the dashboard or with `/config`.")).private()
    }
    fn panel(&self, on: bool, channel: &str, role: &str, quiet: i64) -> Option<Action> {
        on.then(|| Action::Send { channel: channel.into(), card: opt_in(Card::new(Area::General).line(format!("💬 **Dead chat ping is on here.** When this channel goes quiet for {quiet} minutes, <@&{role}> gets a ping and a conversation starter. Want in?"))), ping: Vec::new(), roles: Vec::new() })
    }
    /// The @deadchat role was made: the setup is finished.
    pub fn role_made(&self, role: &str) -> Vec<Action> {
        let Some(s) = self.data().get("setup") else { return Vec::new() };
        self.data().delete("setup");
        let _ = self.settings.set(self.guild, MODULE, "role", &json!(role));
        let channel = self.text("channel").unwrap_or_default();
        self.panel(s["on"].as_bool().unwrap_or(true), &channel, role, s["quiet"].as_i64().unwrap_or(60))
            .into_iter()
            .collect()
    }
    /// Someone talked in the watched channel: only the time is kept (written at most every 30 seconds).
    pub fn on_message(&self, ev: &MessageEvent) {
        if ev.author.bot || Some(ev.place.channel.as_str()) != self.text("channel").as_deref() {
            return;
        }
        last_seen().insert(self.guild.to_string(), ev.at_ms);
        let saved = self.data().get("lastMessageAt").and_then(|v| v.as_i64()).unwrap_or(0);
        if ev.at_ms - saved > SAVE_EVERY {
            self.data().set("lastMessageAt", &json!(ev.at_ms));
        }
    }
    /// Every minute or so: ping when the channel has been quiet long enough (Good Boy 3's check).
    pub fn check(&self, now: i64, _roll: &mut dyn FnMut(i64, i64) -> i64) -> Vec<Action> {
        if !self.settings.bool(self.guild, MODULE, "enabled") {
            return Vec::new();
        }
        let Some(channel) = self.text("channel") else { return Vec::new() };
        let d = self.data();
        let last = last_seen()
            .get(self.guild)
            .copied()
            .unwrap_or(0)
            .max(d.get("lastMessageAt").and_then(|v| v.as_i64()).unwrap_or(0));
        if last == 0 {
            d.set("lastMessageAt", &json!(now));
            last_seen().insert(self.guild.to_string(), now);
            return Vec::new();
        }
        let last_ping = d.get("lastPingAt").and_then(|v| v.as_i64()).unwrap_or(0);
        if !should_ping(now, last, last_ping, self.int("quietMinutes") * MIN, self.int("cooldownMinutes") * MIN) {
            return Vec::new();
        }
        let mins = (now - last + MIN / 2) / MIN;
        let starter = self.next_question();
        let role = self.text("role");
        let quiet = if mins >= 120 { format!("{} hours", (mins + 30) / 60) } else { format!("{mins} minutes") };
        d.set("lastPingAt", &json!(now)); // first: a failed send must not turn into a ping every minute
        let card = Card::new(Area::General).line(format!(
            "{}💬 **Chat has been quiet for {quiet}!**\n{starter}",
            role.as_ref().map(|r| format!("<@&{r}> ")).unwrap_or_default()
        ));
        let card = another(if role.is_some() { opt_in(card) } else { card });
        vec![Action::Send { channel, card, ping: Vec::new(), roles: role.into_iter().collect() }]
    }
    /// The next conversation starter: the server's own ones take every other turn (when it has some), the
    /// built-in ones the rest, each in turn so none repeats until all have been asked.
    pub fn next_question(&self) -> String {
        // one at a time: the quiet-chat ping and an "Another question" press at the same moment must not both
        // read the same place in the order and ask the same question
        static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let d = self.data();
        let own: Vec<String> =
            self.settings.list(self.guild, MODULE, "starters").into_iter().filter(|s| !s.trim().is_empty()).collect();
        let mut recent: Vec<u64> = d
            .get("recent")
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_u64())
            .collect();
        let remember = |q: &str, recent: &mut Vec<u64>| {
            recent.push(fingerprint(q));
            if recent.len() > RECENT_KEPT {
                recent.drain(..recent.len() - RECENT_KEPT);
            }
            d.set("recent", &json!(recent));
        };
        let turn = d.get("turn").and_then(|v| v.as_i64()).unwrap_or(0);
        d.set("turn", &json!(turn + 1));
        if !own.is_empty() && turn % 2 == 0 {
            let at = d.get("ownAt").and_then(|v| v.as_i64()).unwrap_or(0);
            let q = own[(at as usize) % own.len()].clone();
            // a short list of the server's own would come round again quickly: one of them waits until at least
            // OWN_GAP other questions have been asked since it last was
            let gap = recent.len().saturating_sub(OWN_GAP);
            if !recent[gap..].contains(&fingerprint(&q)) {
                d.set("ownAt", &json!(at + 1));
                remember(&q, &mut recent);
                return q;
            }
        }
        let all = questions();
        let topics: Vec<String> = self
            .settings
            .list(self.guild, MODULE, "topics")
            .into_iter()
            .map(|t| t.trim().to_lowercase())
            .filter(|t| TOPICS.iter().any(|(id, _)| id == t))
            .collect();
        let mut at = d.get("askedAt").and_then(|v| v.as_i64()).unwrap_or(0).max(0) as usize;
        let mut round = d.get("round").and_then(|v| v.as_i64()).unwrap_or(0).max(0) as u64;
        // walk this server's order to the next question in a chosen topic (at most once round)
        let mut found = None;
        for _ in 0..all.len() {
            if at >= all.len() {
                at = 0;
                round += 1;
            }
            let (topic, q) = all[nth_in_order(self.guild, round, at, all.len())];
            at += 1;
            // a safety net under the shuffled order: the last questions asked here are never asked again, even
            // if an update changes the list (which changes the order) or the place in it is lost
            if (topics.is_empty() || topics.iter().any(|t| t == topic)) && !recent.contains(&fingerprint(q)) {
                found = Some(q);
                break;
            }
        }
        if let Some(q) = found {
            remember(q, &mut recent);
        }
        d.set("askedAt", &json!(at));
        d.set("round", &json!(round));
        let q = found.unwrap_or(DEFAULT_STARTERS[0]).to_string();
        d.set("lastQuestion", &json!(q));
        q
    }
}

#[cfg(test)]
mod question_tests {
    use super::*;

    #[test]
    fn there_are_over_ten_thousand_questions_and_none_repeat() {
        let all = questions();
        assert!(all.len() >= 10_000, "{}", all.len());
        let mut seen = std::collections::HashSet::new();
        for (topic, q) in all {
            assert!(TOPICS.iter().any(|(id, _)| id == topic), "{topic}");
            assert!(seen.insert(q.to_lowercase()), "twice: {q}");
            assert!(q.len() <= 200 && (q.ends_with('?') || q.ends_with('.') || q.ends_with('!')), "{q}");
            assert!(q.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit()), "{q}");
        }
        // every topic has some
        for (id, _) in TOPICS {
            assert!(all.iter().filter(|(t, _)| t == id).count() >= 10, "{id}");
        }
    }
    fn bot() -> (tempfile::TempDir, crate::Bot) {
        let tmp = tempfile::tempdir().unwrap();
        let bot = crate::Bot::new(gb_data::Store::create(tmp.path().join("eclipse.db")).unwrap());
        bot.on_server("1", "Ghost Town");
        (tmp, bot)
    }
    #[test]
    fn nothing_comes_back_even_when_the_place_in_the_order_is_lost() {
        let (_t, bot) = bot();
        let d = DeadChat { db: &bot.db, settings: &bot.settings, dir: &bot.directory, guild: "1" };
        let mut seen = std::collections::HashSet::new();
        for _ in 0..1500 {
            assert!(seen.insert(d.next_question()));
        }
        // as if an update changed the list, a restore lost the place, or the order started over
        for wipe in [&["askedAt"][..], &["round"], &["askedAt", "round"]] {
            for k in wipe {
                d.data().delete(k);
            }
            d.data().set("round", &json!(7));
            for n in 0..150 {
                let q = d.next_question();
                assert!(seen.insert(q.clone()), "after losing {wipe:?}, question {n} came back: {q}");
            }
        }
    }
    #[test]
    fn a_short_list_of_own_starters_does_not_come_round_every_other_time() {
        let (_t, bot) = bot();
        bot.settings.set("1", MODULE, "starters", &json!(["Our only question?"])).unwrap();
        let d = DeadChat { db: &bot.db, settings: &bot.settings, dir: &bot.directory, guild: "1" };
        let asked: Vec<String> = (0..100).map(|_| d.next_question()).collect();
        let at: Vec<usize> =
            asked.iter().enumerate().filter(|(_, q)| *q == "Our only question?").map(|(i, _)| i).collect();
        assert!(at.len() >= 3, "{at:?}");
        assert!(at.windows(2).all(|w| w[1] - w[0] > OWN_GAP), "{at:?}");
        let built_in: Vec<&String> = asked.iter().filter(|q| *q != "Our only question?").collect();
        assert_eq!(built_in.iter().collect::<std::collections::HashSet<_>>().len(), built_in.len());
    }
    #[test]
    fn each_server_order_reaches_every_question_once() {
        for total in [7usize, 100, questions().len()] {
            for guild in ["700000000000000001", "123"] {
                for round in [0u64, 1, 5] {
                    let mut hit = vec![false; total];
                    for k in 0..total {
                        let i = nth_in_order(guild, round, k, total);
                        assert!(!hit[i], "{guild} round {round}: {i} twice");
                        hit[i] = true;
                    }
                }
            }
        }
        // two servers (and two rounds) start differently
        let n = questions().len();
        let first: Vec<usize> = (0..5).map(|k| nth_in_order("1", 0, k, n)).collect();
        assert_ne!(first, (0..5).map(|k| nth_in_order("2", 0, k, n)).collect::<Vec<_>>());
        assert_ne!(first, (0..5).map(|k| nth_in_order("1", 1, k, n)).collect::<Vec<_>>());
    }
}
