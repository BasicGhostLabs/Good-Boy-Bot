//! The command list Discord shows, kept short. Commands in the same area are grouped under one command, as Discord's
//! own sub-commands: `/mod ban`, `/money pay`, `/server backup create`. Typing a word in Discord's command bar (such as
//! `ban`) finds the part inside its group straight away, so nothing is more than one pick deep. Discord allows only
//! 100 commands and a long flat list is hard to use, which is why they are grouped at all.
//!
//! Nothing else knows about this: the groups are built from the real commands, and what Discord sends (`/mod ban`) is
//! turned back into the real command (`/ban`) before anything runs, so popups, permissions, setup from the dashboard
//! and every module work exactly as before. The old group menus (`gmenu:` dropdowns already posted) still work.

use crate::bot::{commands, CommandSpec, Opt, Sub};
use crate::{Area, Card, Select};
use std::sync::OnceLock;

/// (group, what it is for, the commands inside it). Everyday commands (`/rank`, `/daily`, `/balance`, `/music`,
/// `/help`...) stay on their own so they are one word away. A command whose own parts are grouped (`/ticket type add`)
/// can still go in a group: Discord allows only two levels under a command, so its part is typed `type-add`.
pub const GROUPS: &[(&str, &str, &[&str])] = &[
    (
        "money",
        "Your wallet and the bank: pay, work, the shop and pets",
        &["pay", "bank", "work", "shop", "pet", "rob", "treasury", "exchange", "quests"],
    ),
    (
        "games",
        "Games played with coins, fishing and fun",
        &[
            "slots",
            "blackjack",
            "coinflip",
            "poker",
            "tower",
            "wires",
            "bingo",
            "memory",
            "hangman",
            "trivia",
            "pong",
            "fish",
            "fun",
        ],
    ),
    (
        "me",
        "You: your profile, birthday, time zone, pings and Eclipse ID",
        &[
            "profile",
            "introduce",
            "birthday",
            "afk",
            "timezone",
            "time",
            "notifications",
            "achievements",
            "id",
            "plural",
        ],
    ),
    (
        "social",
        "Marriage, families, roleplay, quotes and finding a group",
        &["marry", "family", "rp", "quote", "party", "highlight", "confess"],
    ),
    ("community", "Reputation, activity stats and who invited whom", &["rep", "stats", "invites", "events"]),
    ("voice", "Your voice room and text-to-speech", &["room", "tts"]),
    (
        "mod",
        "Moderation: warn, time out, kick, ban and clean up (staff)",
        &[
            "warn",
            "unwarn",
            "timeout",
            "untimeout",
            "kick",
            "ban",
            "unban",
            "purge",
            "modhistory",
            "strikes",
            "note",
            "watch",
            "lockdown",
            "security",
            "altcheck",
            "automod",
            "modstats",
            "quarantine",
            "massban",
        ],
    ),
    (
        "staff",
        "Run the server day to day: giveaways, tickets, posts (staff)",
        &[
            "giveaway",
            "ticket",
            "announce",
            "say",
            "sticky",
            "suggestion",
            "tags",
            "arcade",
            "economy-admin",
            "backup",
            "migrate",
            "automation",
        ],
    ),
    (
        "roles",
        "Role menus, reaction roles and automatic roles (staff)",
        &["rolemenu", "reactionrole", "autorole", "gamerole"],
    ),
    (
        "server",
        "Server setup and settings: features, logs, welcome, levels (admins)",
        &[
            "setup",
            "features",
            "move",
            "language",
            "config",
            "channel",
            "health",
            "why",
            "logs",
            "botnews",
            "verify",
            "greeting",
            "images",
            "counting",
            "deadchat",
            "starboard",
            "xp",
            "levels",
            "liveboard",
            "counter",
            "voicehub",
            "feed",
            "webhook",
            "minecraft",
            "clips",
        ],
    ),
];
/// Commands (or parts) Discord is not given because another one already does the same job. They still work from the
/// dashboard and from cards posted before. (command, part; None = the whole command)
pub const HIDDEN: &[(&str, Option<&str>)] = &[
    ("modules", None),
    ("module", None),      // /server features
    ("serverstats", None), // /community stats server
    ("top", None),         // /leaderboard (coins, streaks, fishing...)
    ("report", None),      // right-click a message > Apps > Report message
    ("appeal", None),      // the Appeal button on the warning a member gets by DM
    ("about", None),       // /whatsnew says the version
    ("rep", Some("view")), // same as /community rep check
    ("ticket", Some("type list")),
    ("ticket", Some("type remove")), // /staff ticket buttons lists them and has Delete
    ("music", Some("resume")),       // /music pause carries on when paused
    ("music", Some("forward")),
    ("music", Some("rewind")),   // /music seek +10 and -10
    ("music", Some("voteskip")), // /music skip votes when it isn't your song
];
/// Everyday commands that stay on their own, one word away. Every other command must be in a group above (or hidden):
/// a test fails when a new command is added without a home, so new commands always land next to the ones they go with.
pub const ALONE: &[&str] =
    &["rank", "leaderboard", "daily", "balance", "music", "remind", "poll", "suggest", "help", "whatsnew"];
pub fn hidden(command: &str, part: Option<&str>) -> bool {
    HIDDEN.iter().any(|(c, p)| *c == command && (p.is_none() || *p == part))
}
/// An emoji for each group, for `/help`.
pub fn emoji(group: &str) -> &'static str {
    match group {
        "mod" => "🛡️",
        "money" => "🪙",
        "games" => "🎮",
        "community" => "📈",
        "roles" => "🎭",
        "me" => "🙂",
        "social" => "💬",
        "voice" => "🔊",
        "server" => "⚙️",
        "staff" => "🧰",
        _ => "•",
    }
}

/// A group's name in words, for `/help`.
pub fn label(group: &str) -> &'static str {
    match group {
        "mod" => "Moderation",
        "money" => "Money",
        "games" => "Games",
        "community" => "Community",
        "roles" => "Roles",
        "me" => "You",
        "social" => "Social",
        "voice" => "Voice",
        "server" => "Server setup",
        "staff" => "Running the server",
        _ => "More",
    }
}
/// Groups that are for staff (`/help` shows them to staff only).
pub fn staff_group(group: &str) -> bool {
    matches!(group, "mod" | "staff" | "roles" | "server")
}
fn foldable(_c: &CommandSpec) -> bool {
    true
}
/// How a part is named inside a group: "type add" becomes "type-add" (Discord allows no third level).
fn flat(part: &str) -> String {
    part.replace(' ', "-")
}
/// Which group a command is folded into, if any.
pub fn group_of(command: &str) -> Option<&'static str> {
    let spec = commands().find(|c| c.name == command)?;
    if !foldable(spec) {
        return None;
    }
    GROUPS.iter().find(|(_, _, members)| members.contains(&command)).map(|(g, _, _)| *g)
}
/// The group a command name is, if it is one.
pub fn is_group(name: &str) -> bool {
    GROUPS.iter().any(|(g, _, _)| *g == name)
}
/// How Discord names a real command's part inside its group: `ban` → `ban`, `backup` + `create` → `backup create`.
pub fn sub_for(command: &str, sub: Option<&str>) -> Option<String> {
    group_of(command)?;
    Some(match sub {
        Some(s) => format!("{command} {}", flat(s)),
        None => command.to_string(),
    })
}
/// What Discord sent for a group (`/server backup create` arrives as group `server`, part `backup create`), as the
/// real command and its part. None when the part is not in that group.
pub fn unfold(group: &str, sub: &str) -> Option<(String, Option<String>)> {
    let (name, part) = match sub.split_once(' ') {
        Some((n, p)) => (n, Some(p.to_string())),
        None => (sub, None),
    };
    if group_of(name) != Some(GROUPS.iter().find(|(g, _, _)| *g == group)?.0) {
        return None;
    }
    let spec = commands().find(|c| c.name == name)?;
    // "type-add" is the part "type add"
    let part = part
        .map(|p| spec.subs.iter().find(|s| s.name == p || flat(s.name) == p).map(|s| s.name.to_string()).unwrap_or(p));
    match &part {
        Some(p) if !spec.subs.iter().any(|s| s.name == p) => None,
        None if !spec.subs.is_empty() => None,
        _ => Some((name.to_string(), part)),
    }
}
/// The boxes Discord shows in the command bar for a command (or part). Boxes that must be filled in open a popup
/// instead (as in Good Boy 3), so a command with any of those shows none; a command whose boxes are all optional
/// shows them, and runs straight away when they are left empty (`/rank`, `/help`, `/leaderboard`).
pub fn inline_options(name: &str, sub: Option<&str>, opts: &'static [Opt]) -> &'static [Opt] {
    if opts.is_empty() || opts.iter().any(|o| o.required) || crate::forms::owns_popup(name, sub) {
        &[]
    } else {
        opts
    }
}
/// The commands to register with Discord: the ones left on their own, then each group with its parts.
/// A part's name is "command" or "command part" (the Discord layer nests the second kind one level deeper).
pub fn menu() -> &'static [CommandSpec] {
    static MENU: OnceLock<Vec<CommandSpec>> = OnceLock::new();
    MENU.get_or_init(|| {
        let mut out: Vec<CommandSpec> = commands()
            .filter(|c| group_of(c.name).is_none() && !hidden(c.name, None))
            .map(|c| {
                let subs: Vec<Sub> = c
                    .subs
                    .iter()
                    .filter(|s| !hidden(c.name, Some(s.name)))
                    .map(|s| Sub { options: inline_options(c.name, Some(s.name), s.options), ..*s })
                    .collect();
                CommandSpec {
                    options: inline_options(c.name, None, c.options),
                    subs: Box::leak(subs.into_boxed_slice()),
                    ..*c
                }
            })
            .collect();
        for (group, about, members) in GROUPS {
            let mut subs: Vec<Sub> = Vec::new();
            let mut module = None;
            for spec in members.iter().filter_map(|n| commands().find(|c| c.name == *n && foldable(c))) {
                module.get_or_insert(spec.module);
                if spec.subs.is_empty() {
                    subs.push(Sub {
                        name: spec.name,
                        about: spec.about,
                        options: inline_options(spec.name, None, spec.options),
                    });
                } else {
                    for s in spec.subs.iter().filter(|s| !hidden(spec.name, Some(s.name))) {
                        let name: &'static str = Box::leak(format!("{} {}", spec.name, flat(s.name)).into_boxed_str());
                        subs.push(Sub {
                            name,
                            about: s.about,
                            options: inline_options(spec.name, Some(s.name), s.options),
                        });
                    }
                }
            }
            let Some(module) = module else { continue };
            out.push(CommandSpec {
                name: group,
                about,
                module,
                options: &[],
                subs: Box::leak(subs.into_boxed_slice()),
            });
        }
        out
    })
}
/// The description Discord shows for a set of parts inside a command: a folded command's own summary
/// (`/server backup` → "Server backups..."), or the command's own sub-group text (`/ticket type`).
pub fn part_group_about(command: &str, group: &str) -> &'static str {
    if is_group(command) {
        if let Some(c) = commands().find(|c| c.name == group) {
            return c.about;
        }
    }
    crate::bot::group_about(command, group)
}
fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max - 1).collect::<String>().trim_end())
    }
}
/// What a group's command shows when it arrives with no part (an old Discord list, or a posted menu): a private menu
/// of everything inside it.
pub fn menu_card(group: &str) -> Option<Card> {
    let (_, about, members) = GROUPS.iter().find(|(g, _, _)| *g == group)?;
    let options: Vec<(String, String, Option<String>)> = members
        .iter()
        .filter_map(|n| commands().find(|c| c.name == *n && foldable(c)))
        .map(|c| (clip(&format!("{} · {}", crate::forms::humanize(c.name), c.about), 100), c.name.to_string(), None))
        .collect();
    if options.is_empty() {
        return None;
    }
    Some(Card::new(Area::General).title(about.to_string()).line(format!("Pick what you want to do.\n-# Quicker: type `/{group}` and the part straight away, for example `/{group} {}`.", members[0]))
        .select(Select { id: format!("gmenu:{group}"), placeholder: "Choose…".into(), min: 1, max: 1, options }).private())
}
/// A command with several parts: a second menu for its parts.
fn parts_card(group: &str, spec: &CommandSpec) -> Card {
    let options: Vec<(String, String, Option<String>)> = spec
        .subs
        .iter()
        .take(25)
        .map(|s| (clip(&format!("{} · {}", crate::forms::humanize(s.name), s.about), 100), s.name.to_string(), None))
        .collect();
    Card::new(Area::General)
        .title(format!("{} · {}", crate::forms::humanize(spec.name), spec.about))
        .line("Pick which one.")
        .select(Select {
            id: format!("gmenu:{group}:{}", spec.name),
            placeholder: "Choose…".into(),
            min: 1,
            max: 1,
            options,
        })
        .private()
}
/// Someone picked from a group's menu (`gmenu:<group>` or `gmenu:<group>:<command>`). Either a second menu to show,
/// or the real command to run (which opens its own popup, or answers).
pub enum Picked {
    Menu(Box<Card>),
    Run { name: String, sub: Option<String> },
}
pub fn picked(id: &str, value: &str) -> Option<Picked> {
    let rest = id.strip_prefix("gmenu:")?;
    let (group, command) = match rest.split_once(':') {
        Some((g, c)) => (g, Some(c)),
        None => (rest, None),
    };
    if !is_group(group) {
        return None;
    }
    match command {
        // a part of a command was picked
        Some(c) => {
            if group_of(c) != Some(GROUPS.iter().find(|(g, _, _)| *g == group)?.0) {
                return None;
            }
            let spec = commands().find(|x| x.name == c)?;
            spec.subs
                .iter()
                .any(|s| s.name == value)
                .then(|| Picked::Run { name: c.to_string(), sub: Some(value.to_string()) })
        }
        // a command was picked
        None => {
            if group_of(value) != Some(GROUPS.iter().find(|(g, _, _)| *g == group)?.0) {
                return None;
            }
            let spec = commands().find(|x| x.name == value)?;
            Some(if spec.subs.is_empty() {
                Picked::Run { name: value.to_string(), sub: None }
            } else {
                Picked::Menu(Box::new(parts_card(group, spec)))
            })
        }
    }
}
/// How a member types a command: `/ban` → `/mod ban`, `/rank` → `/rank`.
pub fn path(command: &str) -> String {
    match group_of(command) {
        Some(g) => format!("/{g} {command}"),
        None => format!("/{command}"),
    }
}
/// How a member types a command's part: `/ticket type add` inside /staff is `/staff ticket type-add`.
pub fn part_path(command: &str, part: &str) -> String {
    match group_of(command) {
        Some(g) => format!("/{g} {command} {}", flat(part)),
        None => format!("/{command} {part}"),
    }
}
/// The bot's own help text names commands in backticks (`/ban`, `/backup create`). Folded commands are named the way
/// members now type them: `/mod ban`, `/server backup create`.
pub fn rewrite(text: &str) -> std::borrow::Cow<'_, str> {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        let mut names: Vec<&str> =
            GROUPS.iter().flat_map(|(_, _, m)| m.iter().copied()).filter(|n| group_of(n).is_some()).collect();
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        regex::Regex::new(&format!(
            r"`/({})([^`\w-][^`]*)?`",
            names.iter().map(|n| regex::escape(n)).collect::<Vec<_>>().join("|")
        ))
        .expect("a pattern")
    });
    static OLD: OnceLock<regex::Regex> = OnceLock::new();
    let old = OLD
        .get_or_init(|| regex::Regex::new(r"`/(modules|module|top|serverstats)([^`\w-][^`]*)?`").expect("a pattern"));
    if !text.contains("`/") {
        return std::borrow::Cow::Borrowed(text);
    }
    // commands that another one replaced are named by the one to use now
    let text = old.replace_all(text, |c: &regex::Captures| match &c[1] {
        "top" => "`/leaderboard`".to_string(),
        "serverstats" => "`/community stats server`".to_string(),
        _ => "`/server features`".to_string(),
    });
    let done = re.replace_all(&text, |c: &regex::Captures| {
        let rest = c.get(2).map(|m| m.as_str()).unwrap_or("");
        // a part that is itself grouped ("type add") is typed with a dash inside a group
        let spec = commands().find(|x| x.name == &c[1]);
        let words: Vec<&str> = rest.split_whitespace().collect();
        let rest = match (spec, words.as_slice()) {
            (Some(spec), [a, b, more @ ..]) if spec.subs.iter().any(|s| s.name == format!("{a} {b}")) => {
                format!(" {a}-{b}{}", more.iter().map(|w| format!(" {w}")).collect::<String>())
            }
            _ => rest.to_string(),
        };
        format!("`/{} {}{}`", group_of(&c[1]).unwrap_or(""), &c[1], rest)
    });
    std::borrow::Cow::Owned(done.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_list_is_short_and_every_real_command_can_be_typed() {
        let menu = menu();
        assert!(menu.len() <= 40, "{} commands: {:?}", menu.len(), menu.iter().map(|c| c.name).collect::<Vec<_>>());
        for c in menu.iter().filter(|c| is_group(c.name)) {
            assert!(c.options.is_empty() && c.about.chars().count() <= 100);
            // Discord: at most 25 parts under a command, and 25 inside each sub-group
            let top: std::collections::BTreeSet<&str> =
                c.subs.iter().map(|s| s.name.split(' ').next().unwrap()).collect();
            assert!(top.len() <= 25, "/{} has {} parts", c.name, top.len());
            for t in &top {
                assert!(
                    c.subs.iter().filter(|s| s.name.split(' ').next() == Some(t)).count() <= 25,
                    "/{} {t} has too many parts",
                    c.name
                );
            }
        }
        for real in commands() {
            match group_of(real.name) {
                None if hidden(real.name, None) => {
                    assert!(!menu.iter().any(|m| m.name == real.name), "{} is hidden but listed", real.name)
                }
                None => assert!(menu.iter().any(|m| m.name == real.name), "{} is nowhere on the list", real.name),
                Some(group) => {
                    let g = menu.iter().find(|m| m.name == group).unwrap();
                    let parts: Vec<Option<&str>> = if real.subs.is_empty() {
                        vec![None]
                    } else {
                        real.subs.iter().filter(|s| !hidden(real.name, Some(s.name))).map(|s| Some(s.name)).collect()
                    };
                    for p in parts {
                        let typed = sub_for(real.name, p).unwrap();
                        assert!(g.subs.iter().any(|s| s.name == typed), "/{group} {typed} is not registered");
                        assert_eq!(
                            unfold(group, &typed),
                            Some((real.name.to_string(), p.map(str::to_string))),
                            "/{group} {typed}"
                        );
                    }
                    // the old dropdown menus still lead to it
                    let card = menu_card(group).expect("a menu");
                    let sel = card.select.as_ref().unwrap();
                    assert!(
                        sel.options.len() <= 25 && sel.options.iter().any(|o| o.1 == real.name),
                        "/{group}'s menu lacks {}",
                        real.name
                    );
                }
            }
        }
        // nonsense is refused
        assert!(
            unfold("mod", "balance").is_none()
                && unfold("money", "nonsense").is_none()
                && unfold("server", "backup nonsense").is_none()
                && unfold("server", "backup").is_none()
        );
        assert!(
            picked("gmenu:mod", "balance").is_none()
                && picked("rolemenu:x", "ban").is_none()
                && picked("gmenu:nogroup", "ban").is_none()
        );
    }
    #[test]
    fn every_new_command_is_put_with_the_commands_it_goes_with() {
        for real in commands() {
            let home = group_of(real.name).is_some() || ALONE.contains(&real.name) || hidden(real.name, None);
            assert!(home, "/{} has no group: add it to the group it belongs with in folds::GROUPS (or to ALONE if it is an everyday command)", real.name);
        }
        for a in ALONE {
            assert!(commands().any(|c| c.name == *a) && group_of(a).is_none(), "{a} in ALONE");
        }
    }
    #[test]
    fn only_optional_boxes_show_in_the_command_bar() {
        for c in menu() {
            for o in c.options.iter().chain(c.subs.iter().flat_map(|s| s.options.iter())) {
                assert!(!o.required, "/{} shows a box that must be filled in", c.name);
            }
        }
        let rank = menu().iter().find(|c| c.name == "rank").unwrap();
        assert_eq!(rank.options.len(), 1, "/rank can name a member right in the command bar");
        let help = menu().iter().find(|c| c.name == "help").unwrap();
        assert_eq!(help.options.len(), 1);
    }
    #[test]
    fn help_text_names_commands_the_way_members_type_them() {
        assert_eq!(
            rewrite("Use `/ban` or `/backup create` (not `/musicxyz`). `/rank` stays, and so does https://x/ban"),
            "Use `/mod ban` or `/staff backup create` (not `/musicxyz`). `/rank` stays, and so does https://x/ban"
        );
        assert_eq!(rewrite("Save one with `/backup create`."), "Save one with `/staff backup create`.");
        assert_eq!(rewrite("`/pet` or `/pay` but not `/pets`"), "`/money pet` or `/money pay` but not `/pets`");
        assert_eq!(
            rewrite("Add one with `/ticket type add`, see `/modules` and `/top`."),
            "Add one with `/staff ticket type-add`, see `/server features` and `/leaderboard`."
        );
        assert_eq!(rewrite("no commands here"), "no commands here");
    }
    #[test]
    fn the_guide_in_the_app_knows_the_same_groups() {
        let js = include_str!("../../../launcher/ui/guide.js");
        let block = &js[js.find("window.GBGroups = {").expect("the group list") + 19..];
        let block = &block[..block.find("};").expect("its end")];
        let re = regex::Regex::new(r"(\w+): \[([^\]]*)\]").unwrap();
        let in_guide: Vec<(String, Vec<String>)> = re
            .captures_iter(block)
            .map(|c| {
                (
                    c[1].to_string(),
                    c[2].split(',')
                        .map(|n| n.trim().trim_matches('\'').to_string())
                        .filter(|n| !n.is_empty())
                        .collect(),
                )
            })
            .collect();
        let in_bot: Vec<(String, Vec<String>)> =
            GROUPS.iter().map(|(g, _, m)| (g.to_string(), m.iter().map(|n| n.to_string()).collect())).collect();
        assert_eq!(in_guide, in_bot, "launcher/ui/guide.js GBGroups must match folds::GROUPS");
    }
    #[test]
    fn nothing_is_in_two_groups_and_every_member_really_folds() {
        for (c, p) in HIDDEN {
            let spec = commands().find(|x| x.name == *c).unwrap_or_else(|| panic!("hidden {c} is not a command"));
            assert!(p.is_none_or(|p| spec.subs.iter().any(|s| s.name == p)), "{c} {p:?}");
            assert!(p.is_some() || group_of(c).is_none(), "{c} is hidden and in a group");
        }
        let mut seen = std::collections::HashSet::new();
        for (g, _, members) in GROUPS {
            for m in *members {
                assert!(seen.insert(*m), "{m} is in two groups");
                assert_eq!(group_of(m), Some(*g), "{m} is listed in /{g} but cannot be folded");
            }
        }
    }
}
