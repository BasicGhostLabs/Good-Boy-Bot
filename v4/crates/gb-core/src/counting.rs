//! Counting and word chain: two channel games. The rules and the saved records are Good Boy 3's.

use crate::bot::{CommandSpec, Sub};
use crate::perms::{self, Level, Perm};
use crate::settings::Fallback;
use crate::store::Data;
use crate::{Action, Area, Card, CommandEvent, Db, Def, Kind, MessageEvent, Settings};
use serde_json::{json, Value};

pub const MODULE: &str = "counting";
#[rustfmt::skip]
pub static SETTINGS: &[Def] = &[
    Def { key: "oneAtATime", label: "Nobody can go twice in a row", kind: Kind::Toggle, default: Fallback::Bool(true) },
    Def {
        key: "reactions",
        label: "React ✅ to every right answer",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "saveEvery",
        label: "Right numbers needed to earn a save",
        kind: Kind::Number { min: 0, max: 1000 },
        default: Fallback::Int(50),
    },
    Def {
        key: "maxSaves",
        label: "Most saves a member can hold",
        kind: Kind::Number { min: 1, max: 10 },
        default: Fallback::Int(2),
    },
    Def {
        key: "mathMode",
        label: "Math mode when the channel is busy",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "mathEveryMinutes",
        label: "Minutes between math rounds, at least",
        kind: Kind::Number { min: 5, max: 1440 },
        default: Fallback::Int(30),
    },
    Def {
        key: "ruinTimeout",
        label: "Time out members who keep breaking the game",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "ruinLimit",
        label: "Breaks within 10 minutes before a timeout",
        kind: Kind::Number { min: 2, max: 10 },
        default: Fallback::Int(3),
    },
    Def {
        key: "ruinMinutes",
        label: "Timeout length in minutes (doubles each time that day)",
        kind: Kind::Number { min: 1, max: 1440 },
        default: Fallback::Int(10),
    },
];
/// Breaks are only counted against someone inside this window.
const RUIN_WINDOW_MS: i64 = 10 * 60_000;
/// Two people sending the same number this close together is a race, not a break.
const RACE_MS: i64 = 3_000;
/// The longest timeout this gives (Discord's own limit is 28 days).
const RUIN_MOST_MS: i64 = 24 * 60 * 60_000;
pub const MANAGE: Perm = Perm { key: "counting.manage", level: Level::Admin };
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "counting",
    about: "Counting and word chain channels",
    module: MODULE,
    options: &[],
    subs: &[
        Sub { name: "stats", about: "Current runs, records and top players", options: &[] },
        Sub {
            name: "saves",
            about: "How many saves you have (a save stops you breaking the count once)",
            options: &[],
        },
        Sub { name: "here", about: "(Staff) Turn counting on or off in this channel", options: &[] },
        Sub { name: "words-here", about: "(Staff) Turn the word chain on or off in this channel", options: &[] },
        Sub { name: "reset", about: "(Staff) Start this channel's game again", options: &[] },
    ],
}];
const MAX_USED: usize = 3000;

/// Reads a number or a small sum (+ - * x / and brackets) from the first word. None when it is not one.
pub fn read_number(text: &str) -> Option<f64> {
    let first = text.split_whitespace().next()?;
    let src: Vec<char> = first
        .chars()
        .map(|c| match c {
            '×' | 'x' | 'X' => '*',
            '÷' => '/',
            c => c,
        })
        .collect();
    if src.is_empty()
        || src.len() > 40
        || !src.iter().all(|c| c.is_ascii_digit() || "+-*/().".contains(*c))
        || !src.iter().any(char::is_ascii_digit)
    {
        return None;
    }
    struct P<'a> {
        s: &'a [char],
        k: usize,
    }
    impl P<'_> {
        fn peek(&self) -> Option<char> {
            self.s.get(self.k).copied()
        }
        fn num(&mut self) -> Option<f64> {
            let start = self.k;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.k += 1;
            }
            if self.k == start {
                return None;
            }
            if self.peek() == Some('.') && self.s.get(self.k + 1).is_some_and(|c| c.is_ascii_digit()) {
                self.k += 1;
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.k += 1;
                }
            }
            self.s[start..self.k].iter().collect::<String>().parse().ok()
        }
        fn factor(&mut self, depth: u8) -> Option<f64> {
            if depth > 40 {
                return None;
            }
            match self.peek() {
                Some('-') => {
                    self.k += 1;
                    Some(-self.factor(depth + 1)?)
                }
                Some('(') => {
                    self.k += 1;
                    let v = self.expr(depth + 1)?;
                    if self.peek() != Some(')') {
                        return None;
                    }
                    self.k += 1;
                    Some(v)
                }
                _ => self.num(),
            }
        }
        fn term(&mut self, depth: u8) -> Option<f64> {
            let mut v = self.factor(depth)?;
            while let Some(op @ ('*' | '/')) = self.peek() {
                self.k += 1;
                let r = self.factor(depth)?;
                v = if op == '*' { v * r } else { v / r };
            }
            Some(v)
        }
        fn expr(&mut self, depth: u8) -> Option<f64> {
            let mut v = self.term(depth)?;
            while let Some(op @ ('+' | '-')) = self.peek() {
                self.k += 1;
                let r = self.term(depth)?;
                v = if op == '+' { v + r } else { v - r };
            }
            Some(v)
        }
    }
    let mut p = P { s: &src, k: 0 };
    let v = p.expr(0)?;
    (p.k == src.len() && v.is_finite()).then(|| (v * 1e9).round() / 1e9)
}

pub enum Turn<T> {
    /// Not a move in the game (chatter): ignored.
    Skip,
    Wrong(String),
    Right(T),
}
pub fn check_count(n: i64, last: Option<&str>, user: &str, text: &str, one_at_a_time: bool) -> Turn<i64> {
    let Some(v) = read_number(text) else { return Turn::Skip };
    if one_at_a_time && last == Some(user) {
        return Turn::Wrong("you can't count twice in a row".into());
    }
    if v != (n + 1) as f64 {
        return Turn::Wrong(format!("the next number was **{}**", n + 1));
    }
    Turn::Right(n + 1)
}
pub fn check_word(
    word: Option<&str>,
    last_user: Option<&str>,
    used: &[String],
    user: &str,
    text: &str,
    one_at_a_time: bool,
) -> Turn<String> {
    let w = text.trim().to_lowercase();
    let len = w.chars().count();
    if !(2..=30).contains(&len) || !w.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '-') {
        return Turn::Skip;
    }
    if one_at_a_time && last_user == Some(user) {
        return Turn::Wrong("you can't go twice in a row".into());
    }
    if let Some(need) = word.and_then(|p| p.chars().rfind(|c| c.is_alphabetic())) {
        if !w.starts_with(need) {
            return Turn::Wrong(format!("the word had to start with **{}**", need.to_uppercase()));
        }
    }
    if used.contains(&w) {
        return Turn::Wrong(format!("**{w}** was already used in this chain"));
    }
    Turn::Right(w)
}

fn games(d: &Data) -> serde_json::Map<String, Value> {
    d.get("channels").and_then(|v| v.as_object().cloned()).unwrap_or_default()
}
fn say(channel: &str, text: String) -> Action {
    Action::Send {
        channel: channel.to_string(),
        card: Card::new(Area::Games).line(text),
        ping: Vec::new(),
        roles: Vec::new(),
    }
}

/// Someone deleted the latest number: Good Boy 3 says it, so the count doesn't get lost.
pub fn on_deleted(db: &Db, guild: &str, channel: &str, message: &str) -> Vec<Action> {
    let d = Data { db, guild, module: MODULE };
    if games(&d).get(channel).and_then(|v| v.as_str()) != Some("count") {
        return Vec::new();
    }
    let Some(st) = d.get(&format!("count:{channel}")) else { return Vec::new() };
    if st["msg"].as_str() != Some(message) {
        return Vec::new();
    }
    let n = st["n"].as_i64().unwrap_or(0);
    vec![Action::Send {
        channel: channel.into(),
        card: Card::new(Area::Games).line(format!(
            "👀 <@{}> deleted their number (**{n}**). The next number is **{}**.",
            st["last"].as_str().unwrap_or(""),
            n + 1
        )),
        ping: Vec::new(),
        roles: Vec::new(),
    }]
}
/// "10 minutes", "1 hour and 20 minutes", "1 day".
fn how_long(ms: i64) -> String {
    let m = ms / 60_000;
    let part = |n: i64, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
    match (m / 1440, (m % 1440) / 60, m % 60) {
        (d, 0, 0) if d > 0 => part(d, "day"),
        (0, h, 0) if h > 0 => part(h, "hour"),
        (0, 0, m) => part(m, "minute"),
        (0, h, m) => format!("{} and {}", part(h, "hour"), part(m, "minute")),
        (d, h, _) => format!("{} and {}", part(d, "day"), part(h, "hour")),
    }
}
/// Someone is kept out of the game (timed out for breaking it on purpose): until when, if still.
fn held_until(d: &Data, user: &str, now: i64) -> Option<i64> {
    d.get(&format!("ruin:{user}")).and_then(|v| v["heldUntil"].as_i64()).filter(|&t| t > now)
}
/// A member broke the game (no save used). Breaking it again and again within 10 minutes gets a warning, then a
/// Discord timeout that doubles each time that day. Good Boy keeps them out of the game for that long either way,
/// so it still works for admins (Discord never lets a bot time them out) or when Good Boy's role is too low.
/// Returns a line to add to the break message, and any actions.
fn ruined(d: &Data, settings: &Settings, ev: &MessageEvent, game: &str) -> (Option<String>, Vec<Action>) {
    let guild = ev.guild.as_str();
    if !settings.bool(guild, MODULE, "ruinTimeout") {
        return (None, Vec::new());
    }
    let (user, now) = (ev.author.id.as_str(), ev.at_ms);
    let key = format!("ruin:{user}");
    let mut st = d.get(&key).unwrap_or_else(|| json!({}));
    let mut times: Vec<i64> = st["times"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_i64).filter(|&t| now - t < RUIN_WINDOW_MS).collect())
        .unwrap_or_default();
    times.push(now);
    let limit = settings.int(guild, MODULE, "ruinLimit").clamp(2, 10) as usize;
    let day = now / 86_400_000;
    let earlier = if st["day"].as_i64() == Some(day) { st["today"].as_i64().unwrap_or(0) } else { 0 };
    if times.len() + 1 == limit {
        st["times"] = json!(times);
        d.set(&key, &st);
        let minutes = settings.int(guild, MODULE, "ruinMinutes").clamp(1, 1440);
        let long = ((minutes * 60_000) << earlier.min(10)).min(RUIN_MOST_MS);
        return (
            Some(format!(
                "⚠️ <@{user}>, that's {} breaks in a few minutes. One more and you'll be timed out for {}.",
                times.len(),
                how_long(long)
            )),
            Vec::new(),
        );
    }
    if times.len() < limit {
        st["times"] = json!(times);
        d.set(&key, &st);
        return (None, Vec::new());
    }
    let minutes = settings.int(guild, MODULE, "ruinMinutes").clamp(1, 1440);
    let long = ((minutes * 60_000) << earlier.min(10)).min(RUIN_MOST_MS);
    let until = now + long;
    d.set(&key, &json!({ "times": [], "day": day, "today": earlier + 1, "heldUntil": until }));
    let how_long = how_long(long);
    let can_time_out = ev.author.perms & crate::perms::ADMINISTRATOR == 0;
    let mut out = Vec::new();
    let reason = format!("Kept breaking the {game} on purpose ({} times in 10 minutes)", times.len());
    if can_time_out {
        out.push(Action::Timeout { user: user.to_string(), until_ms: Some(until), reason: reason.clone(), case: 0 });
    }
    let card = Card::new(Area::Games)
        .title(format!("⏳ Timed out for breaking the {game}"))
        .line(format!("<@{user}> broke the {game} in <#{}> {} times in 10 minutes.", ev.place.channel, times.len()))
        .line(if can_time_out {
            format!(
                "Good Boy timed them out for {how_long}. If Discord refused (their highest role is above Good Boy's), \
                 they still can't play the {game} until then."
            )
        } else {
            format!(
                "Discord doesn't let any bot time out an administrator, so Good Boy only keeps them out of the {game} \
                 for {how_long}."
            )
        })
        .line("-# Change or turn this off under Counting in the dashboard.");
    if let Some(a) = crate::logs::to_log(settings, guild, "timeouts", card) {
        out.push(a);
    }
    let line = if can_time_out {
        format!("⏳ <@{user}> keeps breaking the {game}, so they're timed out for {how_long}.")
    } else {
        format!("⏳ <@{user}> keeps breaking the {game}, so they can't play for {how_long}.")
    };
    (Some(line), out)
}
/// A message in a game channel. `xp_on`: math mode's XP can be given here (levels are on and allowed here).
pub fn on_message(
    db: &Db,
    settings: &Settings,
    ev: &MessageEvent,
    xp_on: bool,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Vec<Action> {
    if ev.author.bot || ev.text.is_empty() {
        return Vec::new();
    }
    let d = Data { db, guild: &ev.guild, module: MODULE };
    let ch = ev.place.channel.as_str();
    let Some(kind) = games(&d).get(ch).and_then(|k| k.as_str().map(str::to_string)) else { return Vec::new() };
    let one = settings.bool(&ev.guild, MODULE, "oneAtATime");
    let react =
        |emoji: &str| Action::React { channel: ch.to_string(), message: ev.id.clone(), emoji: emoji.to_string() };
    let user = ev.author.id.as_str();
    if held_until(&d, user, ev.at_ms).is_some() {
        // kept out for breaking it on purpose: their moves are taken away and change nothing
        let is_move = if kind == "count" {
            read_number(&ev.text).is_some()
        } else {
            matches!(check_word(None, None, &[], user, &ev.text, false), Turn::Right(_))
        };
        return if is_move {
            vec![Action::Delete { channel: ch.to_string(), message: ev.id.clone() }]
        } else {
            Vec::new()
        };
    }
    if kind == "count" {
        // a math round: answers instead of numbers until it is over, then counting carries on
        let mut ended = crate::countmath::end_if_over(db, &ev.guild, ch, ev.at_ms);
        if let Some(out) = crate::countmath::during(db, settings, ev, xp_on, roll) {
            return out;
        }
        let key = format!("count:{ch}");
        let st = d.get(&key).unwrap_or_else(|| json!({}));
        let (n, record) = (st["n"].as_i64().unwrap_or(0), st["record"].as_i64().unwrap_or(0));
        // two people sent the same number at once: the slower one isn't breaking anything
        let raced = n > 0
            && read_number(&ev.text) == Some(n as f64)
            && st["last"].as_str().is_some_and(|l| l != user)
            && st["at"].as_i64().is_some_and(|t| (0..=RACE_MS).contains(&(ev.at_ms - t)));
        if raced {
            ended.push(react("⏱️"));
            return ended;
        }
        let out = match check_count(n, st["last"].as_str(), user, &ev.text, one) {
            Turn::Skip => Vec::new(),
            Turn::Right(value) => {
                d.set(
                    &key,
                    &json!({
                        "n": value, "last": user, "record": record.max(value), "msg": ev.id, "lastValue": value,
                        "at": ev.at_ms,
                    }),
                );
                let total = d.add(&format!("cu:{user}"), 1);
                let every = settings.int(&ev.guild, MODULE, "saveEvery");
                let mut out = Vec::new();
                if every > 0 && total % every == 0 {
                    let most = settings.int(&ev.guild, MODULE, "maxSaves").max(1);
                    let have = d.get(&format!("saves:{user}")).and_then(|v| v.as_i64()).unwrap_or(0);
                    if have < most {
                        d.set(&format!("saves:{user}"), &json!(have + 1));
                        out.push(react("🛟"));
                    }
                }
                if settings.bool(&ev.guild, MODULE, "reactions") {
                    out.insert(0, react(if value > record && value % 100 == 0 { "🎉" } else { "✅" }));
                }
                out.extend(crate::countmath::after_count(db, settings, ev, value, xp_on, roll));
                out
            }
            Turn::Wrong(why)
                if n > 0
                    && settings.int(&ev.guild, MODULE, "saveEvery") > 0
                    && d.get(&format!("saves:{user}")).and_then(|v| v.as_i64()).unwrap_or(0) > 0 =>
            {
                // a save: the count carries on, as if the wrong number was never sent
                let left = d.get(&format!("saves:{user}")).and_then(|v| v.as_i64()).unwrap_or(1) - 1;
                d.set(&format!("saves:{user}"), &json!(left));
                vec![react("🛟"), say(ch, format!("🛟 <@{user}> used a save ({why}). The count is still **{n}**, so the next number is **{}**. Saves left: **{left}**.", n + 1))]
            }
            Turn::Wrong(why) => {
                d.set(&key, &json!({ "n": 0, "last": null, "record": record, "msg": null }));
                let tail = if n >= record && n > 0 {
                    " (That was a new record!)".to_string()
                } else {
                    format!(" Best: **{record}**.")
                };
                let mut out = vec![react("❌")];
                let mut text = format!("💥 <@{user}> broke the count at **{n}**: {why}. Start again from **1**!{tail}");
                if n > 0 {
                    let (line, more) = ruined(&d, settings, ev, "count");
                    if let Some(line) = line {
                        text = format!("{text}\n{line}");
                    }
                    out.push(say(ch, text));
                    out.extend(more);
                } else {
                    out.push(say(ch, text));
                }
                out
            }
        };
        ended.extend(out);
        return ended;
    }
    let key = format!("chain:{ch}");
    let st = d.get(&key).unwrap_or_else(|| json!({}));
    let used: Vec<String> = st["used"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let record = st["record"].as_i64().unwrap_or(0);
    match check_word(st["word"].as_str(), st["lastUser"].as_str(), &used, user, &ev.text, one) {
        Turn::Skip => Vec::new(),
        Turn::Right(word) => {
            let mut used = used;
            used.push(word.clone());
            if used.len() > MAX_USED {
                used.drain(..used.len() - MAX_USED);
            }
            d.set(
                &key,
                &json!({ "word": word, "lastUser": user, "record": record.max(used.len() as i64), "used": used, "msg": ev.id }),
            );
            d.add(&format!("wu:{user}"), 1);
            if settings.bool(&ev.guild, MODULE, "reactions") {
                vec![react("✅")]
            } else {
                Vec::new()
            }
        }
        Turn::Wrong(why) => {
            d.set(&key, &json!({ "word": null, "lastUser": null, "used": [], "record": record }));
            let mut text =
                format!("💥 <@{user}> broke the chain after **{}** words: {why}. New chain: any word!", used.len());
            let mut more = Vec::new();
            if !used.is_empty() {
                let (line, extra) = ruined(&d, settings, ev, "word chain");
                if let Some(line) = line {
                    text = format!("{text}\n{line}");
                }
                more = extra;
            }
            let mut out = vec![react("❌"), say(ch, text)];
            out.extend(more);
            out
        }
    }
}

/// The game channels to catch up on after Good Boy was off: (channel, the last move it counted there). A game that
/// hasn't started (or was just broken) has nothing to carry on from, so it isn't listed.
pub fn catch_up_from(db: &Db, guild: &str) -> Vec<(String, String)> {
    let d = Data { db, guild, module: MODULE };
    games(&d)
        .into_iter()
        .filter_map(|(ch, kind)| {
            let st = d.get(&format!("{}:{ch}", if kind == "count" { "count" } else { "chain" }))?;
            let msg = st["msg"].as_str().filter(|m| !m.is_empty())?.to_string();
            Some((ch, msg))
        })
        .collect()
}
/// What members posted in a game channel while Good Boy was off, oldest first: the game carries on from the last
/// right move by the usual rules. Wrong moves from that time are skipped instead of breaking the game (nobody was
/// there to tell them), and each person who made one gets one DM listing theirs. Gives the actions and the moves
/// that counted (for their XP).
pub fn catch_up(
    db: &Db,
    settings: &Settings,
    guild: &str,
    channel: &str,
    missed: &[MessageEvent],
) -> (Vec<Action>, Vec<usize>) {
    let d = Data { db, guild, module: MODULE };
    let Some(kind) = games(&d).get(channel).and_then(|k| k.as_str().map(str::to_string)) else {
        return (Vec::new(), Vec::new());
    };
    // a math round wants answers, not numbers: left alone
    if kind == "count" && crate::countmath::running(db, guild, channel) {
        return (Vec::new(), Vec::new());
    }
    let one = settings.bool(guild, MODULE, "oneAtATime");
    let key = format!("{}:{channel}", if kind == "count" { "count" } else { "chain" });
    let mut st = d.get(&key).unwrap_or_else(|| json!({}));
    let start = st["msg"].as_str().and_then(|m| m.parse::<u64>().ok()).unwrap_or(0);
    let mut moves: Vec<(usize, &MessageEvent)> = missed
        .iter()
        .enumerate()
        .filter(|(_, m)| !m.author.bot && !m.text.is_empty() && m.id.parse::<u64>().is_ok_and(|id| id > start))
        .collect();
    moves.sort_by_key(|(_, m)| m.id.parse::<u64>().unwrap_or(0));
    let (mut counted, mut wrong): (Vec<usize>, Vec<(String, String, String)>) = (Vec::new(), Vec::new());
    let mut last_msg = None;
    for (k, m) in moves {
        let user = m.author.id.as_str();
        if held_until(&d, user, m.at_ms).is_some() {
            continue;
        }
        if kind == "count" {
            let n = st["n"].as_i64().unwrap_or(0);
            match check_count(n, st["last"].as_str(), user, &m.text, one) {
                Turn::Skip => {}
                Turn::Right(v) => {
                    let record = st["record"].as_i64().unwrap_or(0).max(v);
                    st = json!({ "n": v, "last": user, "record": record, "msg": m.id, "lastValue": v, "at": m.at_ms });
                    d.add(&format!("cu:{user}"), 1);
                    counted.push(k);
                    last_msg = Some(m.id.clone());
                }
                Turn::Wrong(why) => wrong.push((user.to_string(), short_text(&m.text), why)),
            }
        } else {
            let used: Vec<String> = st["used"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            match check_word(st["word"].as_str(), st["lastUser"].as_str(), &used, user, &m.text, one) {
                Turn::Skip => {}
                Turn::Right(word) => {
                    let mut used = used;
                    used.push(word.clone());
                    if used.len() > MAX_USED {
                        used.drain(..used.len() - MAX_USED);
                    }
                    let record = st["record"].as_i64().unwrap_or(0).max(used.len() as i64);
                    st = json!({ "word": word, "lastUser": user, "record": record, "used": used, "msg": m.id });
                    d.add(&format!("wu:{user}"), 1);
                    counted.push(k);
                    last_msg = Some(m.id.clone());
                }
                Turn::Wrong(why) => wrong.push((user.to_string(), short_text(&m.text), why)),
            }
        }
    }
    let mut out = Vec::new();
    if let Some(msg) = last_msg {
        d.set(&key, &st);
        if settings.bool(guild, MODULE, "reactions") {
            out.push(Action::React { channel: channel.to_string(), message: msg, emoji: "✅".into() });
        }
        let line = if kind == "count" {
            let n = st["n"].as_i64().unwrap_or(0);
            format!(
                "Good Boy was away for a bit. You counted on without it, up to **{n}**, so the next number is **{}**.",
                n + 1
            )
        } else {
            let w = st["word"].as_str().unwrap_or("");
            format!("Good Boy was away for a bit. You kept the chain going without it; the last word was **{w}**.")
        };
        out.push(say(channel, line));
    }
    // one DM per person, with all of theirs
    let mut people: Vec<&str> = wrong.iter().map(|(u, _, _)| u.as_str()).collect();
    people.sort_unstable();
    people.dedup();
    let game = if kind == "count" { "counting" } else { "word chain" };
    for user in people {
        let mine: Vec<String> = wrong
            .iter()
            .filter(|(u, _, _)| u == user)
            .take(10)
            .map(|(_, text, why)| format!("- \"{text}\": {why}"))
            .collect();
        let card = Card::new(Area::Games)
            .title("That one didn't count")
            .line(format!(
                "Good Boy was away when you posted in <#{channel}>, so it checked the {game} game when it came back. {} (the game wasn't reset):\n{}",
                if mine.len() == 1 { "This was wrong, so it was skipped" } else { "These were wrong, so they were skipped" },
                mine.join("\n")
            ));
        // closed DMs: nothing is posted in the channel instead
        out.push(Action::Dm { user: user.to_string(), card, or_in: None });
    }
    (out, counted)
}
fn short_text(s: &str) -> String {
    let t: String = s.trim().replace(['\n', '"'], " ");
    if t.chars().count() > 40 {
        format!("{}…", t.chars().take(39).collect::<String>())
    } else {
        t
    }
}

pub fn command(db: &Db, ev: &CommandEvent) -> Vec<Action> {
    let d = Data { db, guild: &ev.guild, module: MODULE };
    let private = |text: &str| vec![Action::Reply { card: Card::new(Area::Games).line(text).private() }];
    let ch = ev.place.channel.as_str();
    let sub = ev.sub.as_deref().unwrap_or("stats");
    if sub == "stats" {
        let lines: Vec<String> = games(&d)
            .iter()
            .map(|(c, kind)| {
                if kind == "count" {
                    let st = d.get(&format!("count:{c}")).unwrap_or_default();
                    format!(
                        "🔢 <#{c}> · Now **{}** · Best **{}**",
                        st["n"].as_i64().unwrap_or(0),
                        st["record"].as_i64().unwrap_or(0)
                    )
                } else {
                    let st = d.get(&format!("chain:{c}")).unwrap_or_default();
                    format!(
                        "🔤 <#{c}> · Chain of **{}** · Best **{}**",
                        st["used"].as_array().map_or(0, Vec::len),
                        st["record"].as_i64().unwrap_or(0)
                    )
                }
            })
            .collect();
        let top = |prefix: &str| {
            let mut rows: Vec<(String, i64)> = d
                .list(prefix)
                .into_iter()
                .map(|(k, v)| (k[prefix.len()..].to_string(), v.as_i64().unwrap_or(0)))
                .collect();
            rows.sort_by_key(|r| std::cmp::Reverse(r.1));
            let text = rows
                .iter()
                .take(5)
                .enumerate()
                .map(|(i, (id, n))| format!("{}. <@{id}> · {n}", i + 1))
                .collect::<Vec<_>>()
                .join("\n");
            if text.is_empty() {
                "Nobody yet.".to_string()
            } else {
                text
            }
        };
        let body = if lines.is_empty() {
            "No game channels yet. Staff can start one with `/counting here`.".to_string()
        } else {
            lines.join("\n")
        };
        return vec![Action::Reply {
            card: Card::new(Area::Games)
                .title("🔢 Counting and word chain")
                .line(body)
                .line(format!("**Top counters**\n{}", top("cu:")))
                .line(format!("**Top word chainers**\n{}", top("wu:"))),
        }];
    }
    if sub == "saves" {
        let have = d.get(&format!("saves:{}", ev.member.id)).and_then(|v| v.as_i64()).unwrap_or(0);
        let count = d.get(&format!("cu:{}", ev.member.id)).and_then(|v| v.as_i64()).unwrap_or(0);
        return private(&format!("🛟 You have **{have}** save{}. You've counted **{count}** right numbers. A save stops you breaking the count once.", if have == 1 { "" } else { "s" }));
    }
    if !perms::allowed(db, &ev.guild, &ev.member, MANAGE) {
        return private("You don't have permission for that (`counting.manage`).");
    }
    let mut all = games(&d);
    if sub == "reset" {
        let Some(kind) = all.get(ch).and_then(|k| k.as_str()) else {
            return private("There is no game in this channel.");
        };
        let count = kind == "count";
        if count {
            let mut st = d.get(&format!("count:{ch}")).unwrap_or_else(|| json!({}));
            st["n"] = json!(0);
            st["last"] = Value::Null;
            st["msg"] = Value::Null;
            d.set(&format!("count:{ch}"), &st);
        } else {
            let record = d.get(&format!("chain:{ch}")).and_then(|s| s["record"].as_i64()).unwrap_or(0);
            d.set(&format!("chain:{ch}"), &json!({ "word": null, "lastUser": null, "used": [], "record": record }));
        }
        let mut out = private("Reset.");
        out.push(say(
            ch,
            if count {
                "🔄 The count was reset by staff. Start from **1**!".into()
            } else {
                "🔄 The word chain was reset by staff. Any word!".into()
            },
        ));
        return out;
    }
    let kind = if sub == "here" { "count" } else { "words" };
    let name = if kind == "count" { "Counting" } else { "Word chain" };
    if all.get(ch).and_then(|k| k.as_str()) == Some(kind) {
        all.remove(ch);
        d.set("channels", &Value::Object(all));
        return private(&format!("{name} is off in this channel now."));
    }
    all.insert(ch.to_string(), json!(kind));
    d.set("channels", &Value::Object(all));
    let mut out = private(&format!("✅ {name} is on here."));
    out.push(say(ch, if kind == "count" {
        "🔢 **Counting** starts here! Count up one at a time, starting from **1**. One number each, no counting twice in a row.".into()
    } else {
        "🔤 **Word chain** starts here! Each word starts with the last letter of the one before. No repeats. Any word to begin!".into()
    }));
    out
}
