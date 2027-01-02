//! Giveaways: a card with an Enter button, winners drawn fairly when the time is up, rerolls, and coin prizes
//! paid by themselves. The same tables as Good Boy 3, so a giveaway started there finishes here.
//!
//! One difference from Good Boy 3 for now: whether someone may win (the role a giveaway asks for) is checked
//! when they press Enter, not again at the draw.

use crate::bot::{CommandSpec, Opt, Sub, Takes};
use crate::perms::{self, Level, Perm};
use crate::settings::{Fallback, Kind};
use crate::time::{parse_duration, DAY, MINUTE};
use crate::{Action, Area, ButtonEvent, ButtonStyle, Card, CommandEvent, Db, Def, Settings};
use gb_data::Giveaway;
use serde_json::json;

pub const MODULE: &str = "giveaways";
#[rustfmt::skip]
pub static SETTINGS: &[Def] = &[
    Def {
        key: "bonusRole",
        label: "Bonus role for extra entries",
        kind: Kind::Role,
        default: Fallback::None,
    },
    Def {
        key: "bonusEntries",
        label: "Entries a bonus-role member gets",
        kind: Kind::Number { min: 2, max: 10 },
        default: Fallback::Int(2),
    },
];
pub const MANAGE: Perm = Perm { key: "giveaways.manage", level: Level::Admin };
const ID: Opt =
    Opt { name: "id", about: "Giveaway number", takes: Takes::Whole { min: 1, max: 1_000_000_000 }, required: true };
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "giveaway",
    about: "Start, end or reroll giveaways",
    module: MODULE,
    options: &[],
    subs: &[
        Sub { name: "start", about: "Start a giveaway (opens a form)", options: &[] },
        Sub { name: "end", about: "End a giveaway now and draw the winners", options: &[ID] },
        Sub {
            name: "reroll",
            about: "Pick new winners for an ended giveaway",
            options: &[
                ID,
                Opt {
                    name: "winners",
                    about: "How many new winners (1 if empty)",
                    takes: Takes::Whole { min: 1, max: 20 },
                    required: false,
                },
            ],
        },
        Sub { name: "list", about: "Recent giveaways", options: &[] },
        Sub {
            name: "drop",
            about: "Post a quick drop: the first person to press the button wins",
            options: &[
                Opt {
                    name: "prize",
                    about: "What they win (e.g. 500 coins, a Nitro code by DM)",
                    takes: Takes::Text,
                    required: true,
                },
                Opt {
                    name: "channel",
                    about: "Where to post it (here if empty)",
                    takes: Takes::Channel,
                    required: false,
                },
            ],
        },
        Sub {
            name: "schedule",
            about: "Set up a giveaway that starts later by itself",
            options: &[
                Opt { name: "prize", about: "What they win", takes: Takes::Text, required: true },
                Opt {
                    name: "starts",
                    about: "When it starts, like tomorrow 6pm, friday 8pm or in 3 hours",
                    takes: Takes::Text,
                    required: true,
                },
                Opt {
                    name: "duration",
                    about: "How long it runs once started, like 1d or 6h",
                    takes: Takes::Text,
                    required: true,
                },
                Opt {
                    name: "winners",
                    about: "How many winners (1 if empty)",
                    takes: Takes::Whole { min: 1, max: 20 },
                    required: false,
                },
                Opt {
                    name: "channel",
                    about: "Where to post it (here if empty)",
                    takes: Takes::Channel,
                    required: false,
                },
                Opt { name: "role", about: "Only members with this role can win", takes: Takes::Role, required: false },
            ],
        },
    ],
}];

fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::Games).line(text).private() }]
}
fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max.saturating_sub(1)).collect::<String>())
    }
}
fn many(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}
fn mentions(ids: &[String]) -> String {
    ids.iter().map(|w| format!("<@{w}>")).collect::<Vec<_>>().join(", ")
}
/// "5000 coins" is 5000 (None when the prize is not coins).
pub fn coin_prize(prize: &str) -> Option<i64> {
    let t = prize.trim().to_lowercase();
    let number =
        t.strip_suffix("coins").or_else(|| t.strip_suffix("coin")).or_else(|| t.strip_suffix("🪙"))?.trim_end();
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit() || c == ',') {
        return None;
    }
    number.replace(',', "").parse::<i64>().ok().filter(|n| *n > 0)
}
/// Picks `count` different winners from the pool, each equally likely. `roll(lo, hi)` picks a whole number.
pub fn draw_winners(pool: &[String], count: usize, roll: &mut dyn FnMut(i64, i64) -> i64) -> Vec<String> {
    let mut left: Vec<String> = Vec::new();
    for p in pool {
        if !left.contains(p) {
            left.push(p.clone());
        }
    }
    let mut out = Vec::new();
    while out.len() < count && !left.is_empty() {
        let at = roll(0, left.len() as i64 - 1).clamp(0, left.len() as i64 - 1) as usize;
        out.push(left.remove(at));
    }
    out
}

/// Like draw_winners, but each person's chance grows with their entries (bonus roles). Still different winners.
pub fn draw_weighted(pool: &[(String, i64)], count: usize, roll: &mut dyn FnMut(i64, i64) -> i64) -> Vec<String> {
    let mut left: Vec<(String, i64)> = Vec::new();
    for (p, w) in pool {
        if !left.iter().any(|(q, _)| q == p) {
            left.push((p.clone(), (*w).max(1)));
        }
    }
    let mut out = Vec::new();
    while out.len() < count && !left.is_empty() {
        let total: i64 = left.iter().map(|(_, w)| w).sum();
        let mut ticket = roll(0, total - 1).clamp(0, total - 1);
        let mut at = left.len() - 1;
        for (i, (_, w)) in left.iter().enumerate() {
            if ticket < *w {
                at = i;
                break;
            }
            ticket -= w;
        }
        out.push(left.remove(at).0);
    }
    out
}
/// How many entries this member gets: the bonus role's count, or 1.
pub fn entries_for(settings: &Settings, guild: &str, roles: &[String]) -> i64 {
    match settings.text(guild, MODULE, "bonusRole") {
        Some(r) if !r.is_empty() && roles.contains(&r) => settings.int(guild, MODULE, "bonusEntries").clamp(2, 10),
        _ => 1,
    }
}

fn card(g: &Giveaway, entries: usize) -> Card {
    let ended = g.ended_at.is_some();
    let top = if !ended {
        format!("Press **Enter** to join. Ends <t:{}:R>.", g.ends_at / 1000)
    } else if g.winners.is_empty() {
        "**No winner:** nobody eligible entered.".to_string()
    } else {
        format!("**Winner{}:** {}", many(g.winners.len()), mentions(&g.winners))
    };
    let mut lines =
        vec![top, format!("Hosted by <@{}> · {} winner{}", g.host, g.winner_count, many(g.winner_count as usize))];
    if let Some(role) = &g.role {
        lines.push(format!("You need <@&{role}> to win."));
    }
    if coin_prize(&g.prize).is_some() {
        lines.push("🪙 Coins are paid to the winner automatically.".into());
    }
    lines.push(format!(
        "-# Giveaway #{} · {entries} {}{}",
        g.id,
        if entries == 1 { "entry" } else { "entries" },
        if ended { " · Ended" } else { "" }
    ));
    let mut c = Card::new(if ended { Area::General } else { Area::Money })
        .title(format!("🎉 {}", short(&g.prize, 200)))
        .line(lines.join("\n"));
    // the drawn prize banner; under it one line for each fact, with the end time both as a countdown and a date
    let at = g.ends_at / 1000;
    let mut keep = vec![if !ended {
        format!("⏰ Ends <t:{at}:R> · <t:{at}:f>")
    } else if g.winners.is_empty() {
        "**No winner:** nobody eligible entered.".to_string()
    } else {
        format!("🏆 **Winner{}:** {}", many(g.winners.len()), mentions(&g.winners))
    }];
    keep.push(format!(
        "👥 **{}** {} · hosted by <@{}>",
        crate::card::group(entries as i64),
        if entries == 1 { "person entered" } else { "people entered" },
        g.host
    ));
    if let Some(role) = &g.role {
        keep.push(format!("🔒 Only <@&{role}> can win."));
    }
    if coin_prize(&g.prize).is_some() {
        keep.push("🪙 Coins are paid to the winner automatically.".into());
    }
    keep.push(format!("-# Giveaway #{}{}", g.id, if ended { " · Ended" } else { " · Good luck!" }));
    c.art = Some(crate::Art::Banner(crate::BannerArt {
        kicker: if ended { "Giveaway ended".into() } else { "Giveaway".into() },
        title: short(&g.prize, 120),
        sub: format!("{} winner{}", g.winner_count, many(g.winner_count as usize)),
        avatar_url: None,
        icon: Some("gift".into()),
        badge: None,
        round: false,
        stats: Vec::new(),
        keep,
    }));
    // an ended giveaway keeps its button, greyed out (as in Good Boy 3)
    c.button_full(
        format!("gw:enter:{}", g.id),
        if ended { "Ended" } else { "Enter" },
        ButtonStyle::Good,
        Some("🎁".into()),
        ended,
    )
    .button_with(format!("gw:who:{}", g.id), "Who entered", ButtonStyle::Plain, Some("📜".into()))
}
/// Puts the giveaway's own message back in step with what is saved (entries, winners).
fn refresh(db: &Db, g: &Giveaway) -> Option<Action> {
    let entries = db.get().giveaway_entries(&g.guild, g.id).map(|e| e.len()).unwrap_or(0);
    Some(Action::Edit { channel: g.channel.clone(), message: g.message.clone()?, card: card(g, entries) })
}

/// Draws winners and says who won. `reroll` draws that many new winners from everyone who has not won yet.
/// Gives back the actions and the new winners.
/// `pay_coins`: the economy module is on, so a prize like "5000 coins" is paid.
pub fn finish(
    db: &Db,
    g: &Giveaway,
    reroll: usize,
    now: i64,
    pay_coins: bool,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> (Vec<Action>, Vec<String>) {
    let entries = db.get().giveaway_entries(&g.guild, g.id).unwrap_or_default();
    // someone who has left the server (and not come back) cannot win, as in Good Boy 3
    let gone: Vec<String> = {
        let d = db.get();
        entries
            .iter()
            .filter(|u| {
                d.roster_history(&g.guild, u).map(|h| h.iter().any(|l| l.returned_at.is_none())).unwrap_or(false)
            })
            .cloned()
            .collect()
    };
    let pool: Vec<String> =
        entries.into_iter().filter(|u| !gone.contains(u) && (reroll == 0 || !g.winners.contains(u))).collect();
    let weights: Vec<(String, i64)> = db
        .get()
        .data_list(&g.guild, MODULE, &format!("w:{}:", g.id), 100_000)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(k, v)| Some((k.rsplit(':').next()?.to_string(), v.as_i64()?)))
        .collect();
    let pool: Vec<(String, i64)> = pool
        .into_iter()
        .map(|u| {
            let w = weights.iter().find(|(p, _)| *p == u).map(|(_, w)| *w).unwrap_or(1);
            (u, w)
        })
        .collect();
    let won = draw_weighted(&pool, if reroll > 0 { reroll } else { g.winner_count.max(1) as usize }, roll);
    let mut winners = if reroll > 0 { g.winners.clone() } else { Vec::new() };
    winners.extend(won.iter().cloned());
    let _ = db.get().giveaway_finish(&g.guild, g.id, &winners, now);
    let prize: String = g.prize.chars().take(60).collect();
    db.seen().note(
        &g.guild,
        "giveaway",
        &match (reroll > 0, won.len()) {
            (true, n) => {
                format!("Giveaway #{} ({prize}) was rerolled: {n} new winner{}", g.id, if n == 1 { "" } else { "s" })
            }
            (false, 0) => format!("Giveaway #{} ({prize}) ended with no winner", g.id),
            (false, n) => {
                format!("Giveaway #{} ({prize}) ended with {n} winner{}", g.id, if n == 1 { "" } else { "s" })
            }
        },
    );
    let coins = coin_prize(&g.prize).filter(|_| pay_coins);
    if let Some(coins) = coins {
        let store = db.get();
        // a wallet is made for a winner who never had one, so the prize is never lost
        if store.module_migrate(crate::money::MODULE, gb_data::economy::MIGRATIONS).is_ok() {
            for w in &won {
                let _ = store.wallet(&g.guild, w, None, 0);
                let _ = store.credit(&g.guild, w, coins, &format!("giveaway #{}", g.id));
            }
        }
    }
    let mut out = Vec::new();
    // read first and let go of the database before refreshing, which reads again
    let fresh = db.get().giveaway(&g.guild, g.id).ok().flatten();
    if let Some(fresh) = fresh {
        out.extend(refresh(db, &fresh));
    }
    let text = if won.is_empty() {
        format!(
            "Giveaway #{} for **{}** ended with no {}eligible entries.",
            g.id,
            short(&g.prize, 200),
            if reroll > 0 { "other " } else { "" }
        )
    } else {
        let paid = coins
            .map(|c| format!(" 🪙 {} coins were added to your wallet.", crate::card::group(c)))
            .unwrap_or_default();
        format!(
            "🎉 {}{} {}! You won **{}**.{paid}",
            if reroll > 0 { "New winner" } else { "Congratulations" },
            if reroll > 0 { many(won.len()) } else { "" },
            mentions(&won),
            short(&g.prize, 200)
        )
    };
    out.push(Action::Send {
        channel: g.channel.clone(),
        card: Card::new(Area::Money).line(text),
        ping: won.clone(),
        roles: Vec::new(),
    });
    (out, won)
}

/// Good Boy 3's "Start a giveaway" form.
pub fn start_form(channel: &str) -> Action {
    use crate::{Field, FieldKind};
    Action::Form {
        id: "gw:start".into(),
        title: "Start a giveaway".into(),
        fields: vec![
            Field {
                id: "prize".into(),
                label: "Prize".into(),
                required: true,
                max: 200,
                placeholder: Some("e.g. Nitro Basic, 5000 coins, VIP role for a month".into()),
                ..Default::default()
            },
            Field {
                id: "duration".into(),
                label: "How long? (e.g. 30m, 6h, 2d)".into(),
                required: true,
                max: 10,
                value: Some("1d".into()),
                ..Default::default()
            },
            Field {
                id: "winners".into(),
                label: "How many winners?".into(),
                required: true,
                max: 2,
                value: Some("1".into()),
                ..Default::default()
            },
            Field {
                id: "channel".into(),
                label: "Post it in".into(),
                kind: FieldKind::Channel(vec![0, 5]),
                required: true,
                value: Some(channel.into()),
                ..Default::default()
            },
            Field {
                id: "role".into(),
                label: "Only members with this role can win (optional)".into(),
                kind: FieldKind::Role { most: 1 },
                ..Default::default()
            },
        ],
    }
}
pub fn command(
    db: &Db,
    settings: &Settings,
    ev: &CommandEvent,
    pay_coins: bool,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Vec<Action> {
    if !perms::allowed(db, &ev.guild, &ev.member, MANAGE) {
        return private("You don't have permission for that (`giveaways.manage`).");
    }
    let arg = |k: &str| ev.args.get(k).map(String::as_str);
    let sub = ev.sub.as_deref().unwrap_or("list");
    if sub == "start" && !ev.args.contains_key("prize") {
        // Good Boy 3's private message first, then the form from its button
        let card = Card::new(Area::Money).title("Start a giveaway")
            .line("Pick the prize, how long it runs, how many win and where it goes. Write a prize like **5000 coins** and the coins are paid automatically.")
            .line("-# Only you can see this. The button works for 15 minutes.")
            .button_with(format!("gw:setup:{}", ev.member.id), "Set up the giveaway", ButtonStyle::Good, Some("🎉".into())).private();
        return vec![Action::Reply { card }];
    }
    if sub == "start" {
        let prize = short(arg("prize").unwrap_or("").trim(), 200);
        if prize.is_empty() {
            return private("Write the prize.");
        }
        let Some(ms) = arg("duration").and_then(parse_duration).filter(|ms| (MINUTE..=30 * DAY).contains(ms)) else {
            return private("Pick a time between 1 minute and 30 days, like 30m, 6h or 2d.");
        };
        let winners = arg("winners").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(1).clamp(1, 20);
        let channel = arg("channel").filter(|c| !c.is_empty()).unwrap_or(&ev.place.channel);
        let made = db.get().giveaway_start(
            &ev.guild,
            channel,
            &ev.member.id,
            &prize,
            winners,
            arg("role").filter(|r| !r.is_empty()),
            ev.at_ms,
            ev.at_ms + ms,
        );
        let Ok(g) = made else { return private("The giveaway could not be saved. Try again.") };
        let mut out =
            private(format!("🎉 Giveaway #{} is live in <#{channel}>. It ends <t:{}:R>.", g.id, g.ends_at / 1000));
        out.push(Action::Post {
            channel: channel.to_string(),
            card: card(&g, 0),
            note: format!("gw:{}", g.id),
            ping: Vec::new(),
            roles: Vec::new(),
        });
        return out;
    }
    if sub == "drop" {
        let prize = short(arg("prize").unwrap_or("").trim(), 200);
        if prize.is_empty() {
            return private("Write the prize.");
        }
        let channel = arg("channel").filter(|c| !c.is_empty()).unwrap_or(&ev.place.channel).to_string();
        let token = format!("{:x}", ev.at_ms);
        let _ = db.get().data_set(
            &ev.guild,
            MODULE,
            &format!("drop:{token}"),
            &json!({ "prize": prize, "host": ev.member.id, "channel": channel }),
        );
        let mut out = private(format!("⚡ Drop posted in <#{channel}>. The first person to press the button wins."));
        out.push(Action::Send {
            channel,
            card: drop_card(&prize, &ev.member.id, None, &token),
            ping: Vec::new(),
            roles: Vec::new(),
        });
        return out;
    }
    if sub == "schedule" {
        let prize = short(arg("prize").unwrap_or("").trim(), 200);
        if prize.is_empty() {
            return private("Write the prize.");
        }
        let zone = crate::when::zone_for(
            db,
            settings,
            &ev.guild,
            &ev.member.id,
            settings.int(&ev.guild, crate::reminders::MODULE, "timezoneOffset"),
        );
        let Ok(at) = crate::when::parse(arg("starts").unwrap_or(""), &zone, ev.at_ms) else {
            return private("I couldn't tell when it should start. Try `tomorrow 6pm`, `friday 8pm` or `in 3 hours`.");
        };
        if at <= ev.at_ms || at > ev.at_ms + 60 * DAY {
            return private("Pick a start time in the next 60 days.");
        }
        let Some(ms) = arg("duration").and_then(parse_duration).filter(|ms| (MINUTE..=30 * DAY).contains(ms)) else {
            return private("Pick how long it runs, between 1 minute and 30 days, like 30m, 6h or 2d.");
        };
        let winners = arg("winners").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(1).clamp(1, 20);
        let channel = arg("channel").filter(|c| !c.is_empty()).unwrap_or(&ev.place.channel).to_string();
        let role = arg("role").filter(|r| !r.is_empty());
        let key = format!("sched:{at}:{:x}", ev.at_ms);
        let _ = db.get().data_set(&ev.guild, MODULE, &key, &json!({ "prize": prize, "host": ev.member.id, "channel": channel, "winners": winners, "role": role, "length": ms }));
        let card = Card::new(Area::Money)
            .title("🗓️ Giveaway scheduled")
            .line(format!(
                "**{prize}** starts in <#{channel}> <t:{}:F> (<t:{}:R>) and runs for {}.",
                at / 1000,
                at / 1000,
                crate::time::in_words(ms)
            ))
            .button(format!("gw:unsched:{at}:{:x}", ev.at_ms), "Cancel it", ButtonStyle::Danger)
            .private();
        return vec![Action::Reply { card }];
    }
    if sub == "list" {
        let upcoming = db.get().data_list(&ev.guild, MODULE, "sched:", 25).unwrap_or_default();
        let rows = db.get().giveaways(&ev.guild, 15).unwrap_or_default();
        if rows.is_empty() && upcoming.is_empty() {
            return private("No giveaways yet. Start one with `/giveaway start`.");
        }
        let mut lines: Vec<String> = upcoming
            .iter()
            .map(|(k, v)| {
                format!(
                    "🗓️ {} · Starts <t:{}:R> · <#{}>",
                    short(v["prize"].as_str().unwrap_or("?"), 60),
                    k.split(':').nth(1).and_then(|n| n.parse::<i64>().ok()).unwrap_or(0) / 1000,
                    v["channel"].as_str().unwrap_or("")
                )
            })
            .collect();
        let done: Vec<String> = rows
            .iter()
            .map(|g| {
                let n = db.get().giveaway_entries(&g.guild, g.id).map(|e| e.len()).unwrap_or(0);
                format!(
                    "**#{}** {} · {} · {n} entries · <#{}>",
                    g.id,
                    short(&g.prize, 60),
                    if g.ended_at.is_some() { "Ended".to_string() } else { format!("Ends <t:{}:R>", g.ends_at / 1000) },
                    g.channel
                )
            })
            .collect();
        lines.extend(done);
        return vec![Action::Reply {
            card: Card::new(Area::Money).title("🎉 Giveaways").line(lines.join("\n")).private(),
        }];
    }
    let id = arg("id").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let Some(g) = db.get().giveaway(&ev.guild, id).ok().flatten() else {
        return private(format!("There's no giveaway #{id}."));
    };
    match sub {
        "end" => {
            if g.ended_at.is_some() {
                return private("That giveaway already ended. Use `/giveaway reroll` to pick someone else.");
            }
            let (actions, won) = finish(db, &g, 0, ev.at_ms, pay_coins, roll);
            let mut out = private(if won.is_empty() {
                format!("Ended giveaway #{id}: nobody eligible entered.")
            } else {
                format!("Ended giveaway #{id}. Winner{}: {}", many(won.len()), mentions(&won))
            });
            out.extend(actions);
            out
        }
        "reroll" => {
            if g.ended_at.is_none() {
                return private("That giveaway hasn't ended yet.");
            }
            let n = arg("winners").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 20);
            let (actions, won) = finish(db, &g, n, ev.at_ms, pay_coins, roll);
            let mut out = private(if won.is_empty() {
                "Nobody else is eligible.".to_string()
            } else {
                format!("New winner{}: {}", many(won.len()), mentions(&won))
            });
            out.extend(actions);
            out
        }
        _ => private("Use `/giveaway start`, `drop`, `schedule`, `end`, `reroll` or `list`."),
    }
}

/// The Enter button: joins, or leaves when pressed again.
pub fn button(db: &Db, settings: &Settings, ev: &ButtonEvent, rest: &str, pay_coins: bool) -> Vec<Action> {
    if let Some(token) = rest.strip_prefix("drop:") {
        return press_drop(db, ev, token, pay_coins);
    }
    if let Some(key) = rest.strip_prefix("unsched:") {
        if !perms::allowed(db, &ev.guild, &ev.member, MANAGE) {
            return private("You don't have permission for that (`giveaways.manage`).");
        }
        let key = format!("sched:{key}");
        let had = db.get().data_get(&ev.guild, MODULE, &key).ok().flatten().is_some();
        let _ = db.get().data_delete(&ev.guild, MODULE, &key);
        return vec![Action::Update {
            card: Card::new(Area::Money)
                .line(if had {
                    "Canceled. That giveaway won't start."
                } else {
                    "That giveaway already started or was canceled."
                })
                .private(),
        }];
    }
    if let Some(owner) = rest.strip_prefix("setup:") {
        if owner != ev.member.id {
            return private("That form belongs to someone else. Run the command yourself to get your own.");
        }
        if !perms::allowed(db, &ev.guild, &ev.member, MANAGE) {
            return private("You don't have permission for that (`giveaways.manage`).");
        }
        return vec![start_form(&ev.place.channel)];
    }
    if let Some(id) = rest.strip_prefix("who:").and_then(|n| n.parse::<i64>().ok()) {
        let list = db.get().giveaway_entries(&ev.guild, id).unwrap_or_default();
        if list.is_empty() {
            return private("Nobody has entered yet.");
        }
        let shown: Vec<String> = list.iter().take(40).map(|u| format!("<@{u}>")).collect();
        let more = if list.len() > 40 { format!("\n-# …and {} more", list.len() - 40) } else { String::new() };
        return private(format!("**{} entered**\n{}{more}", list.len(), shown.join(" ")));
    }
    let id = rest.strip_prefix("enter:").and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
    let Some(g) = db.get().giveaway(&ev.guild, id).ok().flatten().filter(|g| g.ended_at.is_none()) else {
        return private("This giveaway has ended.");
    };
    if let Some(role) = g.role.as_ref().filter(|r| !ev.member.roles.contains(r)) {
        return private(format!("You need the <@&{role}> role to enter this one."));
    }
    if ev.member.bot {
        return private("Bots can't enter.");
    }
    let now_in = db.get().giveaway_toggle(&ev.guild, id, &ev.member.id, ev.at_ms).unwrap_or(false);
    let weight = entries_for(settings, &ev.guild, &ev.member.roles);
    let key = format!("w:{id}:{}", ev.member.id);
    if now_in && weight > 1 {
        let _ = db.get().data_set(&ev.guild, MODULE, &key, &json!(weight));
    } else {
        let _ = db.get().data_delete(&ev.guild, MODULE, &key);
    }
    let mut out = private(match (now_in, weight > 1) {
        (true, true) => format!("🎉 You're in with **{weight} entries** thanks to your bonus role! Good luck. Press **Enter** again to leave."),
        (true, false) => "🎉 You're in! Good luck. Press **Enter** again to leave.".to_string(),
        _ => "You left the giveaway.".to_string(),
    });
    out.extend(refresh(db, &g));
    out
}

fn drop_card(prize: &str, host: &str, winner: Option<&str>, token: &str) -> Card {
    let c = Card::new(if winner.is_some() { Area::General } else { Area::Money })
        .title(format!("⚡ Drop: {}", short(prize, 200)));
    match winner {
        None => c.line(format!("The **first** person to press the button wins!\n-# Dropped by <@{host}>")).button_with(
            format!("gw:drop:{token}"),
            "Grab it",
            ButtonStyle::Good,
            Some("⚡".into()),
        ),
        Some(w) => c.line(format!("**Grabbed by <@{w}>!**\n-# Dropped by <@{host}>")).button_full(
            format!("gw:drop:{token}"),
            "Grabbed",
            ButtonStyle::Plain,
            Some("⚡".into()),
            true,
        ),
    }
}
fn press_drop(db: &Db, ev: &ButtonEvent, token: &str, pay_coins: bool) -> Vec<Action> {
    if ev.member.bot {
        return private("Bots can't grab drops.");
    }
    let key = format!("drop:{token}");
    // check and claim while holding the database, so two quick presses can't both win
    let claimed = {
        let store = db.get();
        match store.data_get(&ev.guild, MODULE, &key).ok().flatten() {
            None => Err("This drop is gone."),
            Some(v) if v.get("winner").and_then(|w| w.as_str()).is_some() => {
                Err("Too slow! Someone already grabbed this one.")
            }
            Some(mut v) => {
                v["winner"] = json!(ev.member.id);
                v["at"] = json!(ev.at_ms);
                let _ = store.data_set(&ev.guild, MODULE, &key, &v);
                Ok(v)
            }
        }
    };
    let v = match claimed {
        Ok(v) => v,
        Err(no) => return private(no),
    };
    let prize = v["prize"].as_str().unwrap_or("").to_string();
    let host = v["host"].as_str().unwrap_or("").to_string();
    let coins = coin_prize(&prize).filter(|_| pay_coins);
    if let Some(c) = coins {
        let store = db.get();
        if store.module_migrate(crate::money::MODULE, gb_data::economy::MIGRATIONS).is_ok() {
            let _ = store.wallet(&ev.guild, &ev.member.id, None, 0);
            let _ = store.credit(&ev.guild, &ev.member.id, c, "giveaway drop");
        }
    }
    db.seen().note(&ev.guild, "giveaway", &format!("{} grabbed the drop ({})", ev.member.name, short(&prize, 60)));
    let paid = coins
        .map(|c| format!(" 🪙 {} coins were added to your wallet.", crate::card::group(c)))
        .unwrap_or_else(|| format!(" <@{host}> will get it to you."));
    vec![
        Action::Update { card: drop_card(&prize, &host, Some(&ev.member.id), token) },
        Action::Send {
            channel: ev.place.channel.clone(),
            card: Card::new(Area::Money).line(format!(
                "⚡ <@{}> grabbed **{}** first!{paid}",
                ev.member.id,
                short(&prize, 200)
            )),
            ping: vec![ev.member.id.clone()],
            roles: Vec::new(),
        },
    ]
}

/// The bot's giveaway message was posted: its id is kept so the message can be updated later.
pub fn posted(db: &Db, guild: &str, note: &str, message: &str) {
    if let Some(id) = note.strip_prefix("gw:").and_then(|n| n.parse::<i64>().ok()) {
        let _ = db.get().giveaway_posted(guild, id, message);
    }
}

/// Giveaways whose time is up, in every server.
pub fn due(
    db: &Db,
    now: i64,
    pays: &dyn Fn(&str) -> bool,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Vec<(String, Action)> {
    let list = db.get().giveaways_due(now).unwrap_or_default();
    let mut out = Vec::new();
    // drops are kept a week, so a late press still gets a clear answer
    let drops = db.get().data_everywhere(MODULE, "drop:").unwrap_or_default();
    for (guild, key, _) in drops {
        if i64::from_str_radix(key.trim_start_matches("drop:"), 16).is_ok_and(|made| made < now - 7 * DAY) {
            let _ = db.get().data_delete(&guild, MODULE, &key);
        }
    }
    // scheduled giveaways whose start time came
    let waiting = db.get().data_everywhere(MODULE, "sched:").unwrap_or_default();
    for (guild, key, v) in waiting {
        let at = key.split(':').nth(1).and_then(|n| n.parse::<i64>().ok()).unwrap_or(i64::MAX);
        if at > now {
            continue;
        }
        let _ = db.get().data_delete(&guild, MODULE, &key);
        let channel = v["channel"].as_str().unwrap_or("").to_string();
        let length = v["length"].as_i64().unwrap_or(DAY);
        let made = db.get().giveaway_start(
            &guild,
            &channel,
            v["host"].as_str().unwrap_or(""),
            v["prize"].as_str().unwrap_or("A prize"),
            v["winners"].as_i64().unwrap_or(1),
            v["role"].as_str(),
            now,
            now + length,
        );
        if let Ok(g) = made {
            out.push((
                guild.clone(),
                Action::Post {
                    channel,
                    card: card(&g, 0),
                    note: format!("gw:{}", g.id),
                    ping: Vec::new(),
                    roles: Vec::new(),
                },
            ));
        }
    }
    for g in list {
        let (actions, _) = finish(db, &g, 0, now, pays(&g.guild), roll);
        out.extend(actions.into_iter().map(|a| (g.guild.clone(), a)));
    }
    out
}
