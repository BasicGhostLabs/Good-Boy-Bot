//! Good Boy 3's bot news: tells a server when the bot changes. The admin channel gets every update with its full
//! notes, new modules, and modules turned on or off; the announcements channel gets only what matters to members
//! (the members part of an update, and a short intro the first time a member feature is turned on). Member news can
//! go to the admin channel first as a draft to reword. Nothing is posted twice, and the very first run only
//! remembers where things are. The same settings, data keys and wording as Good Boy 3.

use crate::bot::{CommandSpec, Opt, Sub, Takes};
use crate::perms::{self, Level, Perm};
use crate::settings::Fallback;
use crate::store::Data;
use crate::{Action, Area, ButtonEvent, ButtonStyle, Card, CommandEvent, Db, Def, Field, FormEvent, Kind, Settings};
use serde_json::json;

pub const MODULE: &str = "botnews";
pub const MANAGE: Perm = Perm { key: "botnews.manage", level: Level::Admin };
#[rustfmt::skip]
pub static SETTINGS: &[Def] = &[
    Def {
        key: "adminChannel",
        label: "Admin channel",
        kind: Kind::Channel,
        default: Fallback::None,
    },
    Def {
        key: "announceChannel",
        label: "Announcements channel",
        kind: Kind::Channel,
        default: Fallback::None,
    },
    Def {
        key: "pingRole",
        label: "Role to ping with member news",
        kind: Kind::Role,
        default: Fallback::None,
    },
    Def {
        key: "adminUpdates",
        label: "Admin channel: post every update with its full notes",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "adminModules",
        label: "Admin channel: new modules and modules turned on/off",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "communityUpdates",
        label: "Announcements: what is new for members in each update",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "reviewAnnouncements",
        label: "Check member announcements in the admin channel first",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "announceStyle",
        label: "Announcements look like",
        kind: Kind::Select(&["box", "plain"]),
        default: Fallback::Str("box"),
    },
    Def {
        key: "communityModules",
        label: "Introduce member features when they are first turned on",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
];
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "botnews",
    about: "Bot news: where updates and new modules are posted",
    module: MODULE,
    options: &[],
    subs: &[
        Sub {
            name: "setup",
            about: "Choose the admin channel and the announcements channel",
            options: &[
                Opt {
                    name: "admin_channel",
                    about: "Staff channel: every update with full notes, module changes",
                    takes: Takes::Channel,
                    required: true,
                },
                Opt {
                    name: "announce_channel",
                    about: "Everyone: only news for members",
                    takes: Takes::Channel,
                    required: true,
                },
                Opt {
                    name: "ping_role",
                    about: "Role to ping with member news (optional)",
                    takes: Takes::Role,
                    required: false,
                },
            ],
        },
        Sub { name: "test", about: "Post a test message to both channels", options: &[] },
    ],
}];
/// The changes, newest first (this build's CHANGELOG.md).
pub const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Good Boy 3's member intros: (module, title, text), shown the first time a server turns the feature on.
pub const INTROS: &[(&str, &str, &str)] = &[
    ("clips", "New: a clips channel", "Post a video or a clip link in the clips channel and react to the ones you like. The most popular clips are reposted, and every Monday the clip of the week wins coins. Use /clips top to see the best so far."),
    ("counting", "New: a counting channel", "Count up together, one number at a time. The same person cannot count twice in a row, and a wrong number starts the count over."),
    ("critters", "New: critters", "Wild critters now appear while people chat. The first person to press Catch and type its name keeps it. Use /critters to see your collection, pick a buddy, trade and battle."),
    ("deadchat", "New: dead chat pings", "When chat goes quiet, the bot can ping people who want to talk, with a question to get things going. Press the button on the dead chat message to get these pings, and press it again to stop."),
    ("economy", "New: coins", "Everyone now has a wallet. Use /daily once a day for free coins (a streak earns more), /balance to see what you have, /pay to send coins to someone and /top to see the leaderboard."),
    ("family", "New: families", "You can now marry and adopt other members. Use /marry, then /family tree to see your family as a picture."),
    ("fun", "New: fun commands", "Use /fun to ask the magic 8-ball, roll dice, ship two people or get a conversation topic."),
    ("games", "New: games", "You can now play games with your coins: /slots (the jackpot grows until someone wins it), /blackjack and /coinflip. Use /fish to fish in different spots, find rare catches and upgrade your rod."),
    ("giveaways", "New: giveaways", "When a giveaway is posted, press Enter to join. Winners are picked at random when the timer ends."),
    ("modmail", "New: modmail", "To talk to staff privately, send the bot a direct message. Your message goes to the staff team and their replies come back to your direct messages."),
    ("roleplay", "New: roleplay actions", "You can now hug, pat, boop and bonk each other. Use /rp, pick an action and a member, and they can press the button to return it."),
];

/// Text for a Discord post from Good Boy: no emoji (update posts read as professional notes, for staff and members alike).
/// Arrows and ordinary punctuation stay; doubled spaces left behind are tidied.
pub fn no_emoji(text: &str) -> String {
    let gone = |c: char| matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x200D | 0x20E3 | 0xE0020..=0xE007F);
    let kept: String = text.chars().filter(|c| !gone(*c)).collect();
    kept.lines()
        .map(|l| {
            let lead = l.len() - l.trim_start().len();
            let mut out = l[..lead].to_string();
            let mut last_space = false;
            for c in l[lead..].chars() {
                if c == ' ' {
                    if !last_space {
                        out.push(c);
                    }
                    last_space = true;
                } else {
                    out.push(c);
                    last_space = false;
                }
            }
            out.trim_end().to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// CHANGELOG.md text → (version, body), in file order (Good Boy 3's parseChangelog).
pub fn sections(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, Vec<&str>)> = Vec::new();
    for raw in text.lines() {
        let t = raw.trim_end();
        if let Some(v) = t.strip_prefix("## ").map(str::trim).filter(|v| !v.is_empty() && !v.contains(' ')) {
            out.push((v.to_string(), Vec::new()));
            continue;
        }
        if let Some(cur) = out.last_mut() {
            cur.1.push(raw);
        }
    }
    out.into_iter().map(|(v, l)| (v, l.join("\n").trim().to_string())).collect()
}
/// The What's new page's sections: one per version, newest first. Topic headings (`## Music: ...`) that follow a
/// version belong to it and are kept in its body as `### Topic` lines; the members-only summary is left out.
pub fn by_version(text: &str) -> Vec<(String, String)> {
    let is_version = |t: &str| t.chars().next().is_some_and(|c| c.is_ascii_digit()) && !t.contains(' ');
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut members = false;
    for raw in text.lines() {
        let t = raw.trim();
        let low = t.to_lowercase();
        if low == "<!-- members -->" {
            members = true;
            continue;
        }
        if low == "<!-- /members -->" {
            members = false;
            continue;
        }
        if members {
            continue;
        }
        if let Some(head) = t.strip_prefix("## ").map(str::trim).filter(|v| !v.is_empty()) {
            if is_version(head) {
                out.push((head.to_string(), Vec::new()));
                continue;
            }
            if let Some(cur) = out.last_mut() {
                cur.1.push(String::new());
                cur.1.push(format!("### {head}"));
                continue;
            }
        }
        if let Some(cur) = out.last_mut() {
            cur.1.push(raw.trim_end().to_string());
        }
    }
    out.into_iter()
        .map(|(v, l)| {
            // the closing note under the last version is about this file, not about Good Boy
            let body = l.join("\n");
            let body = body.split("\nPrototype, not for distribution.").next().unwrap_or("").trim().to_string();
            (v, body)
        })
        .collect()
}
/// The members part of a section (between the members markers), or None.
pub fn member_notes(body: &str) -> Option<String> {
    let low = body.to_lowercase();
    let a = low.find("<!-- members -->")? + "<!-- members -->".len();
    let b = low[a..].find("<!-- /members -->")? + a;
    Some(no_emoji(body[a..b].trim())).filter(|t| !t.trim().is_empty())
}
/// A section for Discord: the markers taken out, bold lines as headings, shortened at a line (sectionForDiscord).
pub fn for_discord(body: &str, max: usize) -> String {
    let lines: Vec<String> = body
        .lines()
        .filter(|l| {
            let t = l.trim().to_lowercase();
            t != "<!-- members -->" && t != "<!-- /members -->"
        })
        .map(|l| {
            let t = l.trim();
            if t.len() > 4 && t.starts_with("**") && t.ends_with("**") {
                format!("__{t}__")
            } else {
                l.to_string()
            }
        })
        .collect();
    let all = no_emoji(&lines.join("\n"));
    if all.chars().count() <= max {
        return all;
    }
    let cut: String = all.chars().take(max).collect();
    format!(
        "{}\n…\n*(Shortened. The full list is in CHANGELOG.md.)*",
        cut[..cut.rfind('\n').unwrap_or(cut.len())].trim_end()
    )
}
/// Where the full update notes can be read.
pub const NOTES_PAGE: &str = "https://www.basicghostlabs.com/goodboy/updates";
/// One update's notes, read from its CHANGELOG.md section (the layout in docs/WHATS-NEW-LAYOUT.md).
#[derive(Debug, Default, PartialEq)]
pub struct Notes {
    pub name: Option<String>,
    pub tagline: Option<String>,
    /// (section heading, its items), in order. Items before the first heading have none. An item is one top-level
    /// bullet; its details follow on their own lines as `  - detail`.
    pub groups: Vec<(Option<String>, Vec<String>)>,
    /// The items of the fixes section (FIXES, or "Smaller fixes" in older notes). They are in `groups` too.
    pub fixes: Vec<String>,
}
/// A note with its emoji taken out, so `**🚨 Hacked accounts are stopped.**` (older notes) stays bold in Discord.
fn tidy_item(text: &str) -> String {
    let t = no_emoji(text.trim());
    match t.strip_prefix("**").and_then(|r| r.split_once("**")) {
        Some((title, rest)) => format!("**{}**{}", title.trim(), rest),
        None => t,
    }
}
fn is_fixes(heading: &str) -> bool {
    let h = heading.to_lowercase();
    h == "fixes" || h == "smaller fixes"
}
/// Reads an update's notes. The layout is sections (`### SECURITY`) of bullets, each with optional sub-bullets
/// (`  - detail`). Older notes wrote features as paragraphs starting with a bold title; each paragraph is one item.
pub fn notes(body: &str) -> Notes {
    let mut n = Notes::default();
    let mut members = false;
    // the item being read, and whether more lines join it (a paragraph, or a bullet that runs on)
    let mut item: Option<String> = None;
    let push = |item: &mut Option<String>, n: &mut Notes| {
        if let Some(text) = item.take() {
            if n.groups.is_empty() {
                n.groups.push((None, Vec::new()));
            }
            let g = n.groups.last_mut().unwrap();
            let text = text.lines().map(tidy_item).collect::<Vec<_>>().join("\n  - ");
            if g.0.as_deref().is_some_and(is_fixes) {
                n.fixes.push(text.clone());
            }
            g.1.push(text);
        }
    };
    for raw in body.lines() {
        let t = raw.trim();
        let low = t.to_lowercase();
        if low == "<!-- members -->" || low == "<!-- /members -->" {
            members = low == "<!-- members -->";
            continue;
        }
        if members {
            continue;
        }
        if let Some(c) = t.strip_prefix("<!--").and_then(|c| c.strip_suffix("-->")) {
            if let Some((k, v)) = c.trim().split_once(':') {
                match k.trim() {
                    "name" => n.name = Some(v.trim().to_string()),
                    "tagline" => n.tagline = Some(v.trim().to_string()),
                    _ => {}
                }
            }
            continue;
        }
        if t.starts_with("![") || t.starts_with("Prototype, not for distribution.") {
            continue;
        }
        if let Some(head) = t.strip_prefix("### ").or_else(|| t.strip_prefix("## ")) {
            push(&mut item, &mut n);
            n.groups.push((Some(no_emoji(head.trim())), Vec::new()));
            continue;
        }
        if t.is_empty() {
            push(&mut item, &mut n);
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        if let Some(text) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            if let Some(i) = item.as_mut().filter(|_| indent >= 2) {
                // a detail under the item: kept on its own line
                i.push('\n');
                i.push_str(text);
            } else {
                push(&mut item, &mut n);
                item = Some(text.to_string());
            }
            continue;
        }
        // a line that runs on from the one before it
        match item.as_mut() {
            Some(i) => {
                i.push(' ');
                i.push_str(t);
            }
            None => item = Some(t.to_string()),
        }
    }
    push(&mut item, &mut n);
    n.groups.retain(|g| !g.1.is_empty());
    n
}
/// The admin channel's posts for one update: the whole log, section by section, split between sections (or between
/// items of a long section) so every post fits Discord's limit, then where to read it online.
pub fn admin_update(version: &str, body: &str, from: &str) -> Vec<Card> {
    const ROOM: usize = 3_600;
    const MOST: usize = 10;
    let n = notes(body);
    let mut blocks: Vec<String> = Vec::new();
    for (heading, items) in &n.groups {
        let head = |more: bool| match heading {
            Some(h) if more => format!("## {h} (continued)\n"),
            Some(h) => format!("## {h}\n"),
            None => String::new(),
        };
        let mut block = head(false);
        let mut lines = 0;
        for item in items {
            let line = format!("- {item}\n");
            if lines > 0 && block.chars().count() + line.chars().count() > ROOM {
                blocks.push(block.trim_end().to_string());
                block = head(true);
                lines = 0;
            }
            block.push_str(&line);
            lines += 1;
        }
        blocks.push(block.trim_end().to_string());
    }
    // blocks into posts
    let mut pages: Vec<Vec<String>> = vec![Vec::new()];
    let mut used = 0;
    for b in blocks {
        let size = b.chars().count() + 2;
        if used + size > ROOM && !pages.last().unwrap().is_empty() {
            pages.push(Vec::new());
            used = 0;
        }
        used += size;
        pages.last_mut().unwrap().push(b);
    }
    let cut = pages.len() > MOST;
    pages.truncate(MOST);
    let total = pages.len();
    pages
        .into_iter()
        .enumerate()
        .map(|(k, page)| {
            let mut card = coloured(0x5865f2).title(match (&n.name, k) {
                (Some(name), 0) => format!("Good Boy {version}: {}", no_emoji(name)),
                (None, 0) => format!("Good Boy {version}"),
                _ => format!("Good Boy {version}, continued ({} of {total})", k + 1),
            });
            if k == 0 {
                if let Some(tag) = &n.tagline {
                    card = card.line(no_emoji(tag));
                }
            }
            card = card.line(page.join("\n\n"));
            if k + 1 == total {
                if cut {
                    card = card.line("There's more in the full notes.");
                }
                card = card.line(format!("-# Updated from {from} · Full notes: {NOTES_PAGE}"));
            }
            card
        })
        .collect()
}
/// Compares versions like semver: 4.0.0-dev.7 < 4.0.0-dev.10 < 4.0.0.
pub fn newer(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |v: &str| {
        let (main, pre) = v
            .trim_start_matches('v')
            .split_once('-')
            .map(|(m, p)| (m, Some(p)))
            .unwrap_or((v.trim_start_matches('v'), None));
        let nums: Vec<u64> = main.split('.').map(|x| x.parse().unwrap_or(0)).collect();
        let pre: Option<Vec<(u64, String)>> = pre.map(|p| {
            p.split('.')
                .map(|x| x.parse::<u64>().map(|n| (n, String::new())).unwrap_or((u64::MAX, x.to_string())))
                .collect()
        });
        (nums, pre)
    };
    let ((an, ap), (bn, bp)) = (key(a), key(b));
    an.cmp(&bn).then_with(|| match (ap, bp) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => x.cmp(&y),
    })
}
/// Splits text into Discord-sized messages, between paragraphs, then lines, then words (splitMessage).
pub fn split_message(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest: String = text.trim().to_string();
    while rest.chars().count() > max {
        let head: String = rest.chars().take(max).collect();
        let cut = ["\n\n", "\n", " "]
            .iter()
            .filter_map(|s| head.rfind(s))
            .find(|n| *n > head.len() / 2)
            .unwrap_or(head.len());
        out.push(rest[..cut].trim().to_string());
        rest = rest[cut..].trim().to_string();
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::General).line(text).private() }]
}
fn coloured(c: u32) -> Card {
    let mut card = Card::new(Area::General);
    card.accent = Some(c);
    card
}

pub struct BotNews<'a> {
    pub db: &'a Db,
    pub settings: &'a Settings,
    pub guild: &'a str,
}
impl BotNews<'_> {
    fn data(&self) -> Data<'_> {
        Data { db: self.db, guild: self.guild, module: MODULE }
    }
    fn channel(&self, k: &str) -> Option<String> {
        self.settings.text(self.guild, MODULE, k).filter(|c| !c.is_empty())
    }
    fn admin(&self, card: Card) -> Vec<Action> {
        self.channel("adminChannel")
            .map(|c| vec![Action::Send { channel: c, card, ping: Vec::new(), roles: Vec::new() }])
            .unwrap_or_default()
    }
    /// Member news, as a card with a title (or, with the plain style, a message in parts with the title as a
    /// heading), pinging the role if one is set.
    pub fn post_announcement(&self, text: &str, title: &str) -> Vec<Action> {
        let (text, title) = (&no_emoji(text), &no_emoji(title));
        let Some(channel) = self.channel("announceChannel") else { return Vec::new() };
        let role = self.settings.text(self.guild, MODULE, "pingRole").filter(|r| !r.is_empty());
        if self.settings.text(self.guild, MODULE, "announceStyle").as_deref() != Some("plain") {
            let mut card = coloured(0xf2a93b).title(title);
            for (k, part) in text.trim().split("\n\n").filter(|p| !p.trim().is_empty()).enumerate() {
                if k > 0 {
                    card = card.line("");
                }
                card = card.line(part.trim().chars().take(3600).collect::<String>());
            }
            if card.lines.is_empty() {
                card = card.line(text.chars().take(3600).collect::<String>());
            }
            if let Some(r) = &role {
                card = card.line(format!("-# <@&{r}>"));
            }
            return vec![Action::Send { channel, card, ping: Vec::new(), roles: role.into_iter().collect() }];
        }
        let body = if title.trim().is_empty() { text.to_string() } else { format!("## {title}\n{text}") };
        split_message(&body, if role.is_some() { 1950 } else { 2000 })
            .into_iter()
            .enumerate()
            .map(|(n, part)| {
                let first = n == 0 && role.is_some();
                Action::SendText {
                    channel: channel.clone(),
                    text: if first { format!("<@&{}>\n{part}", role.as_deref().unwrap_or("")) } else { part },
                    ping: Vec::new(),
                    roles: if first { role.clone().into_iter().collect() } else { Vec::new() },
                    video_from: None,
                    note: None,
                }
            })
            .collect()
    }
    /// A heads-up that the bot restarts soon (members' open private windows close when it does). Goes straight to the
    /// announcements channel, with no draft to review: it cannot wait.
    pub fn restart_notice(&self, minutes: u64) -> Vec<Action> {
        let when = if minutes <= 1 { "in a minute".to_string() } else { format!("in {minutes} minutes") };
        self.post_announcement(&format!("Good Boy is restarting {when} for an update. It is back a minute later. Private windows (games, forms) will close when it does, so finish what you are doing first; coins, levels and everything else are kept."), "Good Boy is restarting soon")
    }
    /// Member news goes to the admin channel first as a draft when reviewing is on (and there is one).
    pub fn announce(&self, id: &str, text: &str, title: &str, now: i64) -> Vec<Action> {
        if self.settings.bool(self.guild, MODULE, "reviewAnnouncements") && self.channel("adminChannel").is_some() {
            self.data()
                .set(&format!("draft:{id}"), &json!({ "text": text, "title": title, "status": "waiting", "at": now }));
            return self.admin(
                coloured(0xf2a93b)
                    .title(format!("Draft for the announcements channel: {title}"))
                    .line(text.chars().take(3800).collect::<String>())
                    .line("-# Nothing is posted until someone picks a button. Edit lets you say it in your own words.")
                    .button(format!("botnews:edit:{id}"), "Edit and post", ButtonStyle::Primary)
                    .button(format!("botnews:post:{id}"), "Post as it is", ButtonStyle::Plain)
                    .button(format!("botnews:skip:{id}"), "Skip", ButtonStyle::Danger),
            );
        }
        self.post_announcement(text, title)
    }
    /// The bot started: updates since this server last heard, then modules that are new (both quiet the first time).
    pub fn started(&self, version: &str, changelog: &str, modules: &[(&str, &str)], now: i64) -> Vec<Action> {
        let mut out = Vec::new();
        let d = self.data();
        // No version remembered yet: bot news was set up since the bot last started (it only looks at start), so the
        // version it is starting now is news when an admin channel is waiting for it. Otherwise this is a first run,
        // which only remembers where things are, as in Good Boy 3.
        let remembered = d.get("lastVersion").and_then(|v| v.as_str().map(str::to_string));
        let remembered = match remembered {
            None if self.channel("adminChannel").is_some() || self.channel("announceChannel").is_some() => {
                sections(changelog)
                    .into_iter()
                    .map(|(v, _)| v)
                    .filter(|v| newer(v, version).is_lt())
                    .max_by(|a, b| newer(a, b))
                    .or(Some("0.0.0".into()))
            }
            other => other,
        };
        match remembered {
            None => d.set("lastVersion", &json!(version)),
            Some(last) if newer(version, &last).is_gt() => {
                d.set("lastVersion", &json!(version)); // before posting: a failed post must not repeat on every restart
                let mut news: Vec<(String, String)> = sections(changelog)
                    .into_iter()
                    .filter(|(v, _)| newer(v, &last).is_gt() && newer(v, version).is_le())
                    .collect();
                news.sort_by(|a, b| newer(&a.0, &b.0));
                for (v, body) in news {
                    if self.settings.bool(self.guild, MODULE, "adminUpdates") {
                        for card in admin_update(&v, &body, &last) {
                            out.extend(self.admin(card));
                        }
                    }
                    if let Some(members) =
                        member_notes(&body).filter(|_| self.settings.bool(self.guild, MODULE, "communityUpdates"))
                    {
                        let title = match notes(&body).name {
                            Some(name) => format!("{} is here", no_emoji(&name)),
                            None => format!("What's new in Good Boy {v}"),
                        };
                        out.extend(self.announce(
                            &format!("v{v}"),
                            &format!("{members}\n\n-# Good Boy {v}"),
                            &title,
                            now,
                        ));
                    }
                }
            }
            _ => {}
        }
        let known: Option<Vec<String>> = d.get("knownModules").and_then(|v| serde_json::from_value(v).ok());
        d.set("knownModules", &json!(modules.iter().map(|m| m.0).collect::<Vec<_>>()));
        if let Some(known) = known.filter(|_| self.settings.bool(self.guild, MODULE, "adminModules")) {
            let fresh: Vec<&(&str, &str)> = modules.iter().filter(|m| !known.iter().any(|k| k == m.0)).collect();
            if !fresh.is_empty() {
                out.extend(
                    self.admin(
                        coloured(0x22c38e)
                            .title(if fresh.len() == 1 {
                                "A new module is available".to_string()
                            } else {
                                format!("{} new modules are available", fresh.len())
                            })
                            .line(
                                fresh
                                    .iter()
                                    .map(|(n, about)| {
                                        format!("**{n}** · {}", if about.is_empty() { "no description" } else { about })
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            )
                            .line("-# Turn them on with /module or /modules."),
                    ),
                );
            }
        }
        out
    }
    /// A module was turned on or off here.
    pub fn module_changed(&self, module: &str, enabled: bool, now: i64) -> Vec<Action> {
        if module == MODULE {
            return Vec::new();
        }
        let mut out = Vec::new();
        if self.settings.bool(self.guild, MODULE, "adminModules") {
            out.extend(
                self.admin(
                    coloured(if enabled { 0x22c38e } else { 0x8b97ab })
                        .line(format!("**{module}** was turned {}.", if enabled { "on" } else { "off" })),
                ),
            );
        }
        // members hear about a feature once, the first time it is switched on
        if let Some((_, title, intro)) = INTROS
            .iter()
            .find(|i| i.0 == module)
            .filter(|_| enabled && self.settings.bool(self.guild, MODULE, "communityModules"))
        {
            let key = format!("introduced:{module}");
            if self.data().get(&key).is_none() {
                self.data().set(&key, &json!(now));
                out.extend(self.announce(&format!("m{module}"), intro, title, now));
            }
        }
        out
    }

    pub fn command(&self, ev: &CommandEvent) -> Vec<Action> {
        if !perms::allowed(self.db, self.guild, &ev.member, MANAGE) {
            return private(format!("You don't have permission for that (`{}`).", MANAGE.key));
        }
        if ev.sub.as_deref() == Some("test") {
            let (a, b) = (self.channel("adminChannel"), self.channel("announceChannel"));
            let mut out = private(format!(
                "Admin channel: {} · Announcements: {}{}",
                if a.is_some() { "ready" } else { "not set" },
                if b.is_some() { "ready" } else { "not set" },
                if a.is_none() || b.is_none() {
                    "\nPick the channels with `/botnews setup`, and check I can post there."
                } else {
                    ""
                }
            ));
            if let Some(c) = a {
                out.push(Action::SendText {
                    channel: c,
                    text: "Bot news test: full updates and module changes will be posted here.".into(),
                    ping: Vec::new(),
                    roles: Vec::new(),
                    video_from: None,
                    note: None,
                });
            }
            if let Some(c) = b {
                out.push(Action::SendText {
                    channel: c,
                    text: "Bot news test: news for members will be posted here.".into(),
                    ping: Vec::new(),
                    roles: Vec::new(),
                    video_from: None,
                    note: None,
                });
            }
            return out;
        }
        let arg = |k: &str| ev.args.get(k).filter(|v| !v.is_empty()).cloned();
        for (opt, key) in
            [("admin_channel", "adminChannel"), ("announce_channel", "announceChannel"), ("ping_role", "pingRole")]
        {
            if let Some(v) = arg(opt) {
                let _ = self.settings.set(self.guild, MODULE, key, &json!(v));
            }
        }
        let (admin, ann, role) = (arg("admin_channel"), arg("announce_channel"), arg("ping_role"));
        private(format!("Admin channel: {} · Announcements: {}{}\nChoose what gets posted with `/modules` → botnews → Edit settings. Try it with `/botnews test`.",
            admin.map(|c| format!("<#{c}>")).unwrap_or_else(|| "*not set*".into()), ann.map(|c| format!("<#{c}>")).unwrap_or_else(|| "*not set*".into()), role.map(|r| format!(" · Pinging <@&{r}>")).unwrap_or_default()))
    }
    /// Edit & post, Post as it is, Skip on a draft.
    pub fn press(&self, ev: &ButtonEvent) -> Vec<Action> {
        let p: Vec<&str> = ev.id.splitn(3, ':').collect();
        let (what, id) = (p.get(1).copied().unwrap_or(""), p.get(2).copied().unwrap_or(""));
        if !perms::allowed(self.db, self.guild, &ev.member, MANAGE) {
            return private("Only people who manage bot news can do that.");
        }
        let key = format!("draft:{id}");
        let Some(d) = self.data().get(&key) else { return private("That draft is gone.") };
        let status = d["status"].as_str().unwrap_or("").to_string();
        if status != "waiting" {
            return private(format!("That draft was already {status}."));
        }
        if what == "edit" {
            return vec![Action::Form {
                id: format!("botnews:submit:{id}"),
                title: "Announcement".into(),
                fields: vec![Field {
                    id: "text".into(),
                    label: "Say it your way".into(),
                    long: true,
                    max: 4000,
                    value: d["text"].as_str().map(|t| t.chars().take(4000).collect()),
                    ..Default::default()
                }],
            }];
        }
        let mut done = d.clone();
        done["by"] = json!(ev.member.id);
        done["doneAt"] = json!(ev.at_ms);
        if what == "skip" {
            done["status"] = json!("skipped");
            self.data().set(&key, &done);
            return vec![Action::Update {
                card: Card::new(Area::General).line(format!("Skipped by <@{}>.", ev.member.id)),
            }];
        }
        let posted = self.post_announcement(d["text"].as_str().unwrap_or(""), d["title"].as_str().unwrap_or(""));
        if posted.is_empty() {
            return private("I couldn't post in the announcements channel. Check that I can send messages there.");
        }
        done["status"] = json!("posted");
        self.data().set(&key, &done);
        let mut out =
            vec![Action::Update { card: Card::new(Area::General).line(format!("Posted by <@{}>.", ev.member.id)) }];
        out.extend(posted);
        out
    }
    /// The reworded announcement from the Edit popup.
    pub fn form(&self, ev: &FormEvent) -> Vec<Action> {
        let id = ev.id.trim_start_matches("botnews:submit:");
        if !perms::allowed(self.db, self.guild, &ev.member, MANAGE) {
            return private("Only people who manage bot news can do that.");
        }
        let key = format!("draft:{id}");
        let Some(d) = self.data().get(&key) else { return private("That draft is gone.") };
        if d["status"].as_str() != Some("waiting") {
            return private(format!("That draft was already {}.", d["status"].as_str().unwrap_or("")));
        }
        let text = ev.values.get("text").map(|t| t.trim().to_string()).unwrap_or_default();
        if text.is_empty() {
            return private("Write something to post.");
        }
        let posted = self.post_announcement(&text, d["title"].as_str().unwrap_or(""));
        if posted.is_empty() {
            return private("I couldn't post in the announcements channel. Check that I can send messages there.");
        }
        let mut done = d.clone();
        done["status"] = json!("posted");
        done["by"] = json!(ev.member.id);
        done["doneAt"] = json!(ev.at_ms);
        self.data().set(&key, &done);
        let mut out = private(format!("Posted your version by <@{}>.", ev.member.id));
        out.extend(posted);
        out
    }
}

#[cfg(test)]
mod whats_new_tests {
    use super::*;
    #[test]
    fn update_posts_carry_no_emoji() {
        assert_eq!(
            no_emoji("quick fix \u{1F43E} the app works \u{2728}\u{FE0F} again"),
            "quick fix the app works again"
        );
        assert_eq!(no_emoji("  - keep **bold** and `/code` \u{1F6E0}\u{FE0F}"), "  - keep **bold** and `/code`");
        assert_eq!(no_emoji("a\nb"), "a\nb");
        for (_, body) in sections(CHANGELOG) {
            let n = no_emoji(&body);
            assert!(n.chars().all(|c| !matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF)));
        }
    }
    #[test]
    fn every_version_has_notes_and_topics_stay_with_their_version() {
        let all = by_version(CHANGELOG);
        assert!(all.len() >= 3, "{all:?}");
        for (v, body) in &all {
            assert!(!body.trim().is_empty(), "{v} has no notes");
        }
        assert!(all.iter().all(|(v, _)| v.chars().next().unwrap().is_ascii_digit()), "only versions are sections");
        let four = &all.iter().find(|(v, _)| v == "4.0.0").unwrap().1;
        assert!(four.contains("### Color pickers"));
        assert!(!four.contains("<!--"));
    }
}
#[cfg(test)]
mod post_tests {
    use super::*;
    /// This build's own update, as the admin channel and members would see it.
    #[test]
    fn this_update_posts_cleanly() {
        let (v, body) = sections(CHANGELOG).into_iter().next().unwrap();
        let cards = admin_update(&v, &body, "4.4.2");
        assert!((1..=10).contains(&cards.len()), "{} admin posts", cards.len());
        for c in &cards {
            c.check().unwrap();
        }
        let all: String = cards.iter().map(|c| c.lines.join("\n")).collect::<Vec<_>>().join("\n");
        assert!(!all.contains("<!--") && !all.contains("![") && !all.contains("There's more"), "{all}");
        // every item reaches staff, each section under its heading, and no section is cut off
        let n = notes(&body);
        for (heading, items) in &n.groups {
            if let Some(h) = heading {
                assert!(all.contains(&format!("## {h}\n")), "{h}");
            }
            for item in items {
                assert!(all.contains(&format!("- {item}")), "missing: {item}");
            }
        }
        assert!(all.contains("\n  - "), "details stay under their item");
        assert!(cards.last().unwrap().lines.last().unwrap().contains(NOTES_PAGE));
        if let Some(m) = member_notes(&body) {
            assert!(m.chars().next().is_some_and(|c| c.is_uppercase()), "members post starts with a capital: {m}");
            assert!(!m.to_lowercase().contains("dashboard") && !m.contains("/security"), "staff things stay out: {m}");
            assert!(m.contains("### "), "members post uses sections: {m}");
        }
    }
    #[test]
    fn notes_read_sections_details_and_older_cards() {
        let body = "<!-- name: The Big One -->\n<!-- tagline: Lots. -->\n<!-- members -->\nhi\n<!-- /members -->\n\n### MUSIC\n- Songs play\n  on two lines.\n  - Faster: 3s -> 1s\n  - Louder\n- Covers show.\n\n### FIXES\n- One.\n- Two.\n";
        let n = notes(body);
        assert_eq!((n.name.as_deref(), n.tagline.as_deref()), (Some("The Big One"), Some("Lots.")));
        assert_eq!(
            n.groups,
            vec![
                (
                    Some("MUSIC".to_string()),
                    vec![
                        "Songs play on two lines.\n  - Faster: 3s -> 1s\n  - Louder".to_string(),
                        "Covers show.".to_string()
                    ]
                ),
                (Some("FIXES".to_string()), vec!["One.".to_string(), "Two.".to_string()]),
            ]
        );
        assert_eq!(n.fixes, ["One.", "Two."]);
        // older notes: a paragraph with a bold title is one item
        let old =
            notes("**⬇️ First.** It works.\n![pic](a.png)\n\n### Music\n\n**🎵 Songs.** They play\non two lines.\n");
        assert_eq!(
            old.groups,
            vec![
                (None, vec!["**First.** It works.".to_string()]),
                (Some("Music".to_string()), vec!["**Songs.** They play on two lines.".to_string()])
            ]
        );
    }
}
