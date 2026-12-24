//! "Why isn't this working?" (`/server why`): checks a command or a feature for a member in a channel, one step at a
//! time, and says what is stopping it and who can change that. It looks at the things that cause almost every "it
//! does nothing" report: the feature is off, it is switched off in that channel, the member lacks the permission, a
//! channel or role it uses was deleted, or Good Boy's own role can't do it.

use crate::bot::{commands, Bot, CommandSpec, Opt, Takes, MODULES};
use crate::perms::{self, Level, Perm};
use crate::settings::Kind;
use crate::{Action, Area, Card, CommandEvent};
use serde_json::Value;

pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "why",
    about: "Why isn't something working? Checks a command or feature step by step",
    module: crate::notify::MODULE,
    options: &[
        Opt {
            name: "what",
            about: "A command or feature, such as /birthday or Welcome",
            takes: Takes::Text,
            required: true,
        },
        Opt { name: "member", about: "Check it for someone else (staff)", takes: Takes::Member, required: false },
        Opt { name: "channel", about: "Check it in another channel", takes: Takes::Channel, required: false },
    ],
    subs: &[],
}];

const MANAGE_ROLES: u64 = 1 << 28;
const MANAGE_CHANNELS: u64 = 1 << 4;
const MOVE_MEMBERS: u64 = 1 << 24;
const MODERATE: u64 = 1 << 40;
const BAN: u64 = 1 << 2;
const KICK: u64 = 1 << 1;
const MANAGE_MESSAGES: u64 = 1 << 13;
const CONNECT: u64 = 1 << 20;
const SPEAK: u64 = 1 << 21;
const MANAGE_WEBHOOKS: u64 = 1 << 29;
const VIEW_AUDIT_LOG: u64 = 1 << 7;

/// The Discord permissions Good Boy itself needs for a module's main jobs.
fn bot_needs(module: &str) -> &'static [(u64, &'static str)] {
    match module {
        "moderation" => &[
            (MODERATE, "Time out members"),
            (KICK, "Kick members"),
            (BAN, "Ban members"),
            (MANAGE_MESSAGES, "Manage messages"),
            (VIEW_AUDIT_LOG, "View audit log"),
        ],
        "roles" | "welcome" | "levels" => &[(MANAGE_ROLES, "Manage roles")],
        "tempvoice" => &[(MANAGE_CHANNELS, "Manage channels"), (MOVE_MEMBERS, "Move members")],
        "music" | "tts" => &[(CONNECT, "Connect"), (SPEAK, "Speak")],
        "plural" | "roleplay" => &[(MANAGE_WEBHOOKS, "Manage webhooks"), (MANAGE_MESSAGES, "Manage messages")],
        "tickets" => &[(MANAGE_CHANNELS, "Manage channels"), (MANAGE_ROLES, "Manage roles")],
        _ => &[],
    }
}

/// The permission a command needs, as (key, what it allows, who has it by default).
fn perms_for(spec: &CommandSpec) -> Vec<(&'static str, &'static str, Level)> {
    static LIST: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    let list =
        LIST.get_or_init(|| serde_json::from_str(include_str!("../assets/permissions.json")).unwrap_or_default());
    let exact = match spec.name {
        "ban" | "unban" | "massban" => Some("moderation.ban"),
        "kick" => Some("moderation.kick"),
        "timeout" | "untimeout" | "quarantine" => Some("moderation.timeout"),
        "warn" | "unwarn" | "strikes" => Some("moderation.warn"),
        "purge" => Some("moderation.purge"),
        "modhistory" | "modstats" => Some("moderation.history"),
        "note" | "watch" => Some("moderation.notes"),
        "lockdown" => Some("moderation.lockdown"),
        "security" => Some("moderation.security"),
        "automod" => Some("moderation.automod"),
        "backup" => Some("backup.manage"),
        "music" => Some("music.player"),
        _ => None,
    };
    let staff = crate::folds::group_of(spec.name).is_some_and(crate::folds::staff_group);
    let prefix = match spec.module {
        "money" => "economy",
        m => m,
    };
    let wanted: Vec<String> = match exact {
        Some(k) => vec![k.to_string()],
        None if staff => vec![format!("{prefix}.manage"), format!("{prefix}.admin")],
        None => vec![format!("{prefix}.use"), format!("{prefix}.play")],
    };
    let Some(p) = wanted.iter().find_map(|w| list.iter().find(|p| p["key"].as_str() == Some(w.as_str()))) else {
        return Vec::new();
    };
    let level = match p["default"].as_str() {
        Some("admin") => Level::Admin,
        Some("moderator") => Level::Moderator(None),
        _ => Level::Everyone,
    };
    vec![(p["key"].as_str().unwrap_or(""), p["label"].as_str().unwrap_or(""), level)]
        .into_iter()
        .filter(|(k, _, _)| !k.is_empty())
        .collect()
}

/// What was asked about: a command (its real name) and the module it belongs to.
fn find(what: &str) -> Option<(Option<&'static CommandSpec>, &'static str)> {
    let words: Vec<String> = what.trim().trim_start_matches('/').split_whitespace().map(|w| w.to_lowercase()).collect();
    let first = words.first()?;
    // "/mod ban", "/server backup create": the command inside the group
    let name = if crate::folds::is_group(first) && words.len() > 1 {
        crate::folds::unfold(first, &words[1..].join(" ")).map(|(n, _)| n).unwrap_or_else(|| words[1].clone())
    } else {
        first.clone()
    };
    if let Some(spec) = commands().find(|c| c.name == name) {
        return Some((Some(spec), spec.module));
    }
    let plain = what.trim().to_lowercase();
    MODULES
        .iter()
        .find(|m| m.id == plain || m.name.to_lowercase() == plain || m.name.to_lowercase().starts_with(&plain))
        .map(|m| (None, m.id))
}

impl Bot {
    pub(crate) fn why(&self, ev: &CommandEvent) -> Vec<Action> {
        let g = ev.guild.as_str();
        let what = ev.args.get("what").map(String::as_str).unwrap_or("").trim();
        let reply = |card: Card| vec![Action::Reply { card: card.private() }];
        let Some((spec, module)) = find(what) else {
            return reply(Card::new(Area::General).line(format!(
                "I couldn't find a command or feature called **{}**. Try a command such as `/birthday`, or a feature such as `Welcome`.",
                what.chars().take(60).collect::<String>()
            )));
        };
        let staff = ev.member.perms
            & (crate::perms::ADMINISTRATOR | MODERATE | KICK | BAN | MANAGE_MESSAGES | crate::perms::MANAGE_GUILD)
            != 0;
        let member = match &ev.target {
            Some(m) if m.id != ev.member.id && !staff => {
                return reply(Card::new(Area::General).line(
                    "Only staff can check this for someone else. Leave out the member to check it for yourself.",
                ));
            }
            Some(m) => m.clone(),
            None => ev.member.clone(),
        };
        let channel = ev.args.get("channel").cloned().unwrap_or_else(|| ev.place.base().to_string());
        let module_name = MODULES.iter().find(|m| m.id == module).map(|m| m.name).unwrap_or(module);
        let thing = match spec {
            Some(s) => format!("`/{}`", s.name),
            None => format!("**{module_name}**"),
        };
        let who = if member.id == ev.member.id { "you".to_string() } else { format!("<@{}>", member.id) };
        // (fine, what was checked)
        let mut steps: Vec<(bool, String)> = Vec::new();

        let always = module == crate::notify::MODULE;
        let on = always || self.module_on(g, module);
        steps.push((on, if on {
            format!("The **{module_name}** feature is on.")
        } else {
            format!("The **{module_name}** feature is turned off in this server. An admin (Manage Server) can turn it on on the dashboard's Modules page, or with the button that shows when someone tries it.")
        }));

        let admin = member.perms & (crate::perms::ADMINISTRATOR | crate::perms::MANAGE_GUILD) != 0;
        let off_here = !always && crate::Place::channel(&channel).is_in(&self.settings.off_channels(g, module));
        steps.push((!off_here || admin, match (off_here, admin) {
            (false, _) => format!("It isn't switched off in <#{channel}>."),
            (true, true) => format!("It's switched off in <#{channel}>, but admins can still use it there. Members can't."),
            (true, false) => format!("It's switched off in <#{channel}>. An admin can change that on the dashboard: {module_name} > Switched off in these channels."),
        }));

        if let Some(spec) = spec {
            for (key, label, level) in perms_for(spec) {
                let ok = perms::allowed(&self.db, g, &member, Perm { key, level });
                let roles = self.db.get().perm_roles(g, key).unwrap_or_default();
                let names: Vec<String> = roles.iter().map(|r| format!("<@&{r}>")).collect();
                let label = label.trim_end_matches('.');
                steps.push((ok, if ok {
                    format!("{who} may: {label}.")
                } else if !names.is_empty() {
                    format!("{} can't: {label}. Only {} can (and admins). An admin can change this on the dashboard's Access page.", capital(&who), names.join(", "))
                } else {
                    let needs = match level { Level::Admin | Level::Moderator(Some(_)) => "admins", Level::Moderator(None) => "moderators", Level::Everyone => "everyone" };
                    format!("{} can't: {label}. By default only {needs} can. An admin can give it to more roles on the dashboard's Access page.", capital(&who))
                }));
            }
        }

        // channels and roles the feature uses that are gone, or roles above Good Boy's
        let channels = self.directory.channels(g);
        let my_top = self.directory.my_top(g);
        for def in self.settings.defs(module) {
            let v = self.settings.get(g, module, def.key);
            let ids: Vec<String> = match &v {
                Value::String(s) if !s.is_empty() => vec![s.clone()],
                Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                _ => Vec::new(),
            };
            match def.kind {
                Kind::Channel if !channels.is_empty() => {
                    for id in ids.iter().filter(|id| id.chars().all(|c| c.is_ascii_digit())) {
                        if !channels.iter().any(|c| &c.id == id) {
                            steps.push((
                                false,
                                format!(
                                    "**{}** is set to a channel that was deleted. Pick another one on the dashboard.",
                                    def.label
                                ),
                            ));
                        }
                    }
                }
                Kind::Role => {
                    for id in ids.iter().filter(|id| id.chars().all(|c| c.is_ascii_digit())) {
                        match self.directory.role(g, id) {
                            None if self.directory.role_count(g) > 0 => steps.push((false, format!("**{}** is set to a role that was deleted. Pick another one on the dashboard.", def.label))),
                            Some(r) if my_top.is_some_and(|t| r.position >= t) => steps.push((false, format!("**{}** uses the **{}** role, which is above Good Boy's own role, so Good Boy can't give or take it. Drag Good Boy's role above it in Server Settings > Roles.", def.label, r.name))),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }

        // Good Boy's own Discord permissions
        if let Some(mine) = self.directory.my_power(g) {
            if mine & crate::perms::ADMINISTRATOR == 0 {
                let missing: Vec<&str> =
                    bot_needs(module).iter().filter(|(b, _)| mine & b == 0).map(|(_, n)| *n).collect();
                steps.push((missing.is_empty(), if missing.is_empty() {
                    "Good Boy has the Discord permissions it needs for this.".into()
                } else {
                    format!("Good Boy is missing Discord permissions it needs: **{}**. Give them to Good Boy's role in Server Settings > Roles.", missing.join("**, **"))
                }));
            }
        }

        let first_bad = steps.iter().find(|(ok, _)| !ok).map(|(_, t)| t.clone());
        let mut card = Card::new(Area::General).title(format!("🔎 Checking {thing} for {who}"));
        card = card.line(match &first_bad {
            Some(t) => format!("**Most likely:** {t}"),
            None => "Everything Good Boy can check looks fine.".to_string(),
        });
        card = card.line("---").line(
            steps.iter().map(|(ok, t)| format!("{} {t}", if *ok { "✅" } else { "❌" })).collect::<Vec<_>>().join("\n"),
        );
        if first_bad.is_none() {
            card = card.line("If a command doesn't show up at all, check Server Settings > Integrations > Good Boy: a command, role or channel may be blocked there. If Good Boy doesn't answer at all, it may be offline or restarting.");
        }
        reply(card)
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
