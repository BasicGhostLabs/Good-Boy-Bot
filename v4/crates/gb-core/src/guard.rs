//! Server security, in the moderation module: the security check-up (`/security check`, with a button to fix each
//! problem it can), alerts when someone is given dangerous permissions (and undoing them), the automatic lockdown
//! when a raid or anti-nuke goes off, and the panic button (`/security panic`: lock everything, empty voice and
//! pause invites at once).

use crate::bot::{CommandSpec, Directory, Opt, Sub, Takes};
use crate::moderation::MODULE;
use crate::modplus::{ModPlus, LOCKDOWN};
use crate::perms::{self, Level, Perm};
use crate::shield::DANGEROUS;
use crate::store::Data;
use crate::{Action, Area, ButtonEvent, ButtonStyle, Card, CommandEvent, Db, Member, Settings};
use serde_json::{json, Value};

/// Running the check-up and fixing what it finds needs Manage Server.
pub const SECURITY: Perm = Perm { key: "moderation.security", level: Level::Moderator(Some(1 << 5)) };
const ADMINISTRATOR: u64 = 1 << 3;
const MENTION_EVERYONE: u64 = 1 << 17;
/// What the check-up says @everyone should never have: the dangerous ones, plus pinging everyone.
const EVERYONE_RISKY: u64 = DANGEROUS | MENTION_EVERYONE | (1 << 13) | (1 << 30) | (1 << 43);
const DAY: i64 = 86_400_000;

pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "security",
    about: "Check the server's security, and the panic button (staff)",
    module: MODULE,
    options: &[],
    subs: &[
        Sub { name: "check", about: "Look for security problems, with a button to fix each one", options: &[] },
        Sub {
            name: "panic",
            about: "Lock every channel, move people out of voice and pause invites, all at once",
            options: &[Opt { name: "reason", about: "What is happening", takes: Takes::Text, required: false }],
        },
        Sub { name: "calm", about: "End the panic: open every channel and let people join again", options: &[] },
    ],
}];

fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::Moderation).line(text).private() }]
}
fn plural(n: usize, one: &str) -> String {
    crate::card::count(n as i64, one)
}

pub struct Guard<'a> {
    pub db: &'a Db,
    pub settings: &'a Settings,
    pub dir: &'a Directory,
    pub guild: &'a str,
}

/// One thing the check-up looked at.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// Short id, used by its fix button.
    pub id: &'static str,
    pub ok: bool,
    /// How much it matters when it isn't fine: 3 serious, 2 important, 1 worth doing.
    pub weight: u8,
    pub text: String,
    /// The fix button's label, when the bot can fix it.
    pub fix: Option<&'static str>,
}

impl Guard<'_> {
    fn data(&self) -> Data<'_> {
        Data { db: self.db, guild: self.guild, module: MODULE }
    }
    fn plus(&self) -> ModPlus<'_> {
        ModPlus { db: self.db, settings: self.settings, dir: self.dir, guild: self.guild }
    }
    fn may(&self, m: &Member, p: Perm) -> bool {
        perms::allowed(self.db, self.guild, m, p)
    }

    /// Everything the check-up looks at, worst first.
    pub fn findings(&self, now: i64) -> Vec<Finding> {
        let g = self.guild;
        let s = self.settings;
        let mut out = Vec::new();
        let mut add = |id, ok, weight, text: String, fix| out.push(Finding { id, ok, weight, text, fix });

        // @everyone
        let everyone = self.dir.role(g, g).map(|r| r.perms).unwrap_or(0);
        let risky = everyone & EVERYONE_RISKY;
        add(
            "everyone",
            risky == 0,
            3,
            if risky == 0 {
                "@everyone has no risky permissions.".into()
            } else {
                format!("@everyone (every member) can {}.", perm_words(risky))
            },
            Some("Take them away"),
        );

        // roles that can wreck the server, and who is above the bot
        let roles: Vec<crate::bot::RoleFacts> =
            self.dir.all_role_facts(g).into_iter().filter(|(id, _)| id != g).map(|(_, r)| r).collect();
        let admins: Vec<&crate::bot::RoleFacts> =
            roles.iter().filter(|r| !r.managed && r.perms & ADMINISTRATOR != 0).collect();
        add(
            "admins",
            admins.len() <= 3,
            2,
            if admins.len() <= 3 {
                format!("{} with Administrator.", plural(admins.len(), "role"))
            } else {
                format!(
                    "{} have Administrator ({}). Each one can do anything, so keep it to as few as you can.",
                    plural(admins.len(), "role"),
                    admins.iter().take(5).map(|r| format!("**{}**", r.name)).collect::<Vec<_>>().join(", ")
                )
            },
            None,
        );
        let bot_admins: Vec<&crate::bot::RoleFacts> = roles
            .iter()
            .filter(|r| r.managed && r.perms & ADMINISTRATOR != 0 && Some(r.position) != self.dir.my_top(g))
            .collect();
        add(
            "bots",
            bot_admins.is_empty(),
            2,
            if bot_admins.is_empty() {
                "No other bot has Administrator.".into()
            } else {
                format!(
                    "{} Administrator ({}). If one of them is taken over, it can wipe the server.",
                    if bot_admins.len() == 1 {
                        "1 other bot has".to_string()
                    } else {
                        format!("{} other bots have", bot_admins.len())
                    },
                    bot_admins.iter().take(5).map(|r| format!("**{}**", r.name)).collect::<Vec<_>>().join(", ")
                )
            },
            None,
        );
        if let Some(top) = self.dir.my_top(g) {
            let above: Vec<&crate::bot::RoleFacts> =
                roles.iter().filter(|r| !r.managed && r.position > top && r.perms & DANGEROUS != 0).collect();
            add(
                "above",
                above.is_empty(),
                2,
                if above.is_empty() {
                    "Good Boy's role is above every staff role, so it can stop any of them.".into()
                } else {
                    format!(
                        "{} with staff powers {} above Good Boy's, so it can't stop {} if an account there is hacked ({}). Drag Good Boy's role higher in Server Settings > Roles.",
                        plural(above.len(), "role"),
                        if above.len() == 1 { "is" } else { "are" },
                        if above.len() == 1 { "it" } else { "them" },
                        above.iter().take(5).map(|r| format!("**{}**", r.name)).collect::<Vec<_>>().join(", ")
                    )
                },
                None,
            );
        }

        // Discord's own safety settings
        let facts = self.dir.guild_facts(g);
        if facts.known {
            add(
                "verify",
                facts.verification >= 2,
                2,
                if facts.verification >= 2 {
                    "New members must have an account at least 5 minutes old with a checked email.".into()
                } else {
                    "Brand-new accounts can talk straight away (Discord's verification level is low).".into()
                },
                Some("Set it to medium"),
            );
            add(
                "filter",
                facts.content_filter >= 2,
                1,
                if facts.content_filter >= 2 {
                    "Discord scans everyone's pictures for adult content.".into()
                } else {
                    "Discord doesn't scan every member's pictures for adult content.".into()
                },
                Some("Scan everyone's"),
            );
            add(
                "mfa",
                facts.mfa >= 1,
                2,
                if facts.mfa >= 1 {
                    "Moderators must have two-factor sign-in on.".into()
                } else {
                    "Moderators don't need two-factor sign-in. Most stolen accounts have it off. Only the owner can turn this on: Server Settings > Safety Setup > Require 2FA for moderator actions.".into()
                },
                None,
            );
        }

        // Good Boy's own protection
        let on = |k: &str| s.bool(g, MODULE, k);
        add(
            "antinuke",
            on("antiNuke"),
            3,
            if on("antiNuke") {
                "Anti-nuke is on.".into()
            } else {
                "Anti-nuke is off: nobody stops someone deleting channels and roles or banning everyone.".into()
            },
            Some("Turn it on"),
        );
        add(
            "raid",
            on("raidProtection"),
            2,
            if on("raidProtection") {
                "Raid protection is on.".into()
            } else {
                "Raid protection is off: nobody is told when lots of accounts join at once.".into()
            },
            Some("Turn it on"),
        );
        let hacked = s.text(g, MODULE, "hackedAction").unwrap_or_default();
        add(
            "hacked",
            hacked != "off",
            3,
            if hacked != "off" {
                "Hacked accounts are caught.".into()
            } else {
                "Hacked account protection is off.".into()
            },
            Some("Turn it on"),
        );
        let alerts = s.text(g, MODULE, "permAlerts").unwrap_or_default();
        add(
            "perms",
            alerts != "off",
            2,
            if alerts != "off" {
                "Staff are told when someone is given dangerous permissions.".into()
            } else {
                "Nobody is told when someone is given dangerous permissions.".into()
            },
            Some("Turn it on"),
        );
        let auto = s.text(g, MODULE, "autoLockdown").unwrap_or_default();
        add(
            "autolock",
            auto != "off",
            1,
            if auto != "off" {
                "The server locks itself when an attack starts.".into()
            } else {
                "The server won't lock itself when an attack starts.".into()
            },
            Some("Turn it on"),
        );
        let scams = on("automodScams");
        add(
            "scams",
            scams,
            2,
            if scams {
                "Scam and phishing links are removed.".into()
            } else {
                "Scam and phishing links aren't removed.".into()
            },
            Some("Turn it on"),
        );
        let log = crate::logs::log_channel(s, g, "shield");
        add(
            "log",
            log.is_some(),
            2,
            if log.is_some() {
                "Security alerts have a channel to go to.".into()
            } else {
                "There's no mod log channel, so security alerts have nowhere to go. Pick one on the dashboard (Moderation > Mod log channel) or with `/logs`.".into()
            },
            None,
        );

        // backups
        let backup_on = self.db.get().module_enabled(g, crate::backup::MODULE).unwrap_or(false);
        let newest = self.db.get().backups(g).unwrap_or_default().first().map(|b| b.1);
        let fresh = newest.is_some_and(|at| now - at < 7 * DAY);
        add(
            "backup",
            backup_on && fresh,
            2,
            match (backup_on, newest) {
                (true, Some(at)) if fresh => format!("The newest backup is from <t:{}:R>.", at / 1000),
                (_, Some(at)) => {
                    format!("The newest backup is from <t:{}:R>. Make a new one so a wipe loses less.", at / 1000)
                }
                _ => "There's no backup of the server's channels and roles.".into(),
            },
            Some("Back up now"),
        );
        let keep = s.int(g, MODULE, "keepMessages");
        add(
            "messages",
            keep > 0,
            1,
            if keep > 0 {
                format!("The newest {keep} messages in each channel are kept, to put back after a wipe.")
            } else {
                "Messages aren't kept, so a wipe loses the chat.".into()
            },
            Some("Keep 200"),
        );

        out.sort_by_key(|f| (f.ok, std::cmp::Reverse(f.weight)));
        out
    }

    /// The check-up card: a score, what's wrong (with fix buttons) and what's fine.
    pub fn report(&self, now: i64) -> Card {
        let all = self.findings(now);
        let total: u32 = all.iter().map(|f| u32::from(f.weight)).sum();
        let got: u32 = all.iter().filter(|f| f.ok).map(|f| u32::from(f.weight)).sum();
        let score = (got * 100).checked_div(total).unwrap_or(100);
        let bad: Vec<&Finding> = all.iter().filter(|f| !f.ok).collect();
        let grade = match score {
            90.. => "🟢 Well protected",
            70..=89 => "🟡 Mostly protected",
            _ => "🔴 Needs work",
        };
        let mut card = Card::new(Area::Moderation)
            .title("🛡️ Security check-up")
            .line(format!("**{grade}**: {score} out of 100"))
            .bar(i64::from(got), i64::from(total), format!("{score}/100"));
        if bad.is_empty() {
            card = card.line("Nothing to fix. 🎉");
        } else {
            card = card.line("---").line("**To fix**");
            for f in &bad {
                let mark = match f.weight {
                    3 => "🔴",
                    2 => "🟠",
                    _ => "🟡",
                };
                card = card.line(format!("{mark} {}", f.text));
            }
        }
        let good: Vec<&Finding> = all.iter().filter(|f| f.ok).collect();
        if !good.is_empty() {
            card = card.line("---").line("**Looks good**");
            card = card.line(good.iter().map(|f| format!("✅ {}", f.text)).collect::<Vec<_>>().join("\n"));
        }
        for f in bad.iter().filter(|f| f.fix.is_some()).take(20) {
            let style = if f.weight == 3 { ButtonStyle::Danger } else { ButtonStyle::Primary };
            card = card.button(
                format!("sec:fix:{}", f.id),
                format!("{}: {}", fix_name(f.id), f.fix.unwrap_or("Fix")),
                style,
            );
        }
        card.button("sec:again", "Check again", ButtonStyle::Plain)
            .line("-# Fix buttons need the Manage Server permission.")
    }

    /// What one fix button does. Err: why it can't be done.
    fn fix(&self, what: &str, by: &str, now: i64) -> Result<Vec<Action>, String> {
        let g = self.guild;
        let set = |key: &str, v: Value| {
            self.settings.set_by(g, MODULE, key, &v, Some(by), now).map(|_| Vec::new()).map_err(|e| e.to_string())
        };
        match what {
            "everyone" => {
                let now_perms = self.dir.role(g, g).map(|r| r.perms).unwrap_or(0);
                Ok(vec![Action::RolePerms {
                    role: g.into(),
                    perms: now_perms & !EVERYONE_RISKY,
                    reason: "Security check-up: risky permissions taken from @everyone".into(),
                }])
            }
            "verify" => Ok(vec![Action::GuildSafety {
                verification: Some(2),
                content_filter: None,
                reason: "Security check-up".into(),
            }]),
            "filter" => Ok(vec![Action::GuildSafety {
                verification: None,
                content_filter: Some(2),
                reason: "Security check-up".into(),
            }]),
            "antinuke" => set("antiNuke", json!(true)),
            "raid" => set("raidProtection", json!(true)),
            "hacked" => set("hackedAction", json!("lock")),
            "perms" => set("permAlerts", json!("alert")),
            "autolock" => set("autoLockdown", json!("both")),
            "scams" => set("automodScams", json!(true)),
            "messages" => set("keepMessages", json!(200)),
            "backup" => {
                self.db.get().set_module_enabled(g, crate::backup::MODULE, true).map_err(|e| e.to_string())?;
                Ok(vec![Action::Backup { id: None, by: by.into(), restore: false }])
            }
            _ => Err("That fix isn't known.".into()),
        }
    }

    pub fn command(&self, ev: &CommandEvent) -> Vec<Action> {
        match ev.sub.as_deref().unwrap_or("check") {
            "panic" => self.panic(&ev.member, ev.args.get("reason").map(String::as_str).unwrap_or(""), ev.at_ms),
            "calm" => self.calm(&ev.member),
            _ => {
                if !self.may(&ev.member, SECURITY) {
                    return refuse(SECURITY);
                }
                vec![Action::Reply { card: self.report(ev.at_ms).private() }]
            }
        }
    }

    /// The panic button: every channel locked, voice emptied, invites and DMs between members paused for a day.
    pub fn panic(&self, who: &Member, reason: &str, now: i64) -> Vec<Action> {
        if !self.may(who, LOCKDOWN) {
            return refuse(LOCKDOWN);
        }
        let reason = reason.trim();
        let reason = if reason.is_empty() {
            "Panic button".to_string()
        } else {
            format!("Panic button: {}", reason.chars().take(280).collect::<String>())
        };
        let plus = self.plus();
        let mut out = Vec::new();
        let clear = plus.voice_to_clear(&who.id);
        let moved = clear.len();
        if !plus.locked() {
            out.extend(plus.lock(&who.id, &reason, "all", clear, now, None));
        }
        out.push(Action::PauseInvites { hours: 24, reason: reason.clone() });
        self.data().set("panic", &json!({ "by": who.id, "at": now }));
        out.insert(
            0,
            Action::Reply {
                card: Card::new(Area::Moderation)
                    .title("🚨 Panic button pressed")
                    .line(format!(
                        "Locking every channel{}, pausing invites and DMs between members for 24 hours, and saving a backup with every channel's messages.",
                        if moved > 0 { format!(", moving {} out of voice", plural(moved, "member")) } else { String::new() }
                    ))
                    .line("When it's over, use `/security calm` to undo all of it.")
                    .private(),
            },
        );
        out.extend(crate::logs::to_log(
            self.settings,
            self.guild,
            "shield",
            Card::new(Area::Moderation)
                .title("🚨 Panic button")
                .line(format!("<@{}> pressed the panic button. {reason}.", who.id)),
        ));
        out
    }

    /// Undo the panic button.
    pub fn calm(&self, who: &Member) -> Vec<Action> {
        if !self.may(who, LOCKDOWN) {
            return refuse(LOCKDOWN);
        }
        let plus = self.plus();
        let panicked = self.data().get("panic").is_some();
        if !panicked && !plus.locked() {
            return private("Nothing to calm: the server isn't locked and invites aren't paused by Good Boy.");
        }
        self.data().delete("panic");
        let mut out = private("🔓 Opening every channel again and letting people join.");
        if plus.locked() {
            out.extend(plus.unlock(&who.id, None));
        }
        out.push(Action::PauseInvites { hours: 0, reason: format!("Panic over ({})", who.id) });
        out
    }

    /// Raid protection or anti-nuke just went off: lock the server if the server asked for that.
    /// `why` is "raid" or "nuke".
    pub fn attack(&self, why: &str, now: i64) -> Vec<Action> {
        let mode = self.settings.text(self.guild, MODULE, "autoLockdown").unwrap_or_default();
        if !(mode == "both" || mode == why) {
            return Vec::new();
        }
        let plus = self.plus();
        if plus.locked() {
            return Vec::new();
        }
        let minutes = self.settings.int(self.guild, MODULE, "autoLockdownMinutes");
        let until = (minutes > 0).then_some(now + minutes * 60_000);
        let me = self.dir.me().unwrap_or_default();
        let reason = match why {
            "raid" => "Automatic: lots of accounts joined at once",
            _ => "Automatic: someone was deleting or banning fast",
        };
        plus.lock(&me, reason, "all", Vec::new(), now, until)
    }

    /// An automatic lockdown past its time opens again.
    pub fn due(&self, now: i64) -> Vec<Action> {
        let Some(l) = self.data().get("lockdown") else { return Vec::new() };
        match l["until"].as_i64() {
            Some(u) if u <= now => self.plus().unlock(
                &self.dir.me().unwrap_or_default(),
                Some("The automatic lockdown ended on its own. Use `/lockdown on` to lock again."),
            ),
            _ => Vec::new(),
        }
    }

    /// Someone changed permissions in a way that hands out power (from Discord's audit log). Staff are told, and in
    /// "undo" mode it is put back at once unless the owner did it. `immune`: the person holds an anti-nuke immune role.
    pub fn perm_change(&self, executor: &str, change: PermChange, immune: bool, now: i64) -> Vec<Action> {
        let mode = self.settings.text(self.guild, MODULE, "permAlerts").unwrap_or_else(|| "alert".into());
        let me = self.dir.me().unwrap_or_default();
        if mode == "off" || executor == me {
            return Vec::new();
        }
        let g = self.guild;
        let (what, undo): (String, Value) = match &change {
            PermChange::RolePerms { role, old, new } => {
                let added = new & !old & (DANGEROUS | MENTION_EVERYONE);
                if added == 0 {
                    return Vec::new();
                }
                let name = if role == g {
                    "@everyone".to_string()
                } else {
                    self.dir.role(g, role).map(|r| format!("**{}**", r.name)).unwrap_or_else(|| format!("<@&{role}>"))
                };
                (
                    format!("gave the {name} role {}", perm_words(added)),
                    json!({ "kind": "perms", "role": role, "old": old, "new": new }),
                )
            }
            PermChange::RoleGiven { user, roles } => {
                let risky: Vec<&String> = roles
                    .iter()
                    .filter(|r| self.dir.role(g, r).is_some_and(|f| !f.managed && f.perms & DANGEROUS != 0))
                    .collect();
                if risky.is_empty() {
                    return Vec::new();
                }
                let powers = risky.iter().filter_map(|r| self.dir.role(g, r)).fold(0, |a, f| a | f.perms) & DANGEROUS;
                (
                    format!(
                        "gave <@{user}> {} ({})",
                        risky.iter().map(|r| format!("<@&{r}>")).collect::<Vec<_>>().join(", "),
                        perm_words(powers)
                    ),
                    json!({ "kind": "role", "user": user, "roles": risky }),
                )
            }
            PermChange::BotAdded { bot } => (format!("added the bot <@{bot}>"), json!({ "kind": "bot", "bot": bot })),
        };
        let owner = self.dir.owner(g);
        let by_owner = owner.as_deref() == Some(executor);
        let n = self.data().get("pa:n").and_then(|v| v.as_i64()).unwrap_or(0) + 1;
        self.data().set("pa:n", &json!(n));
        let auto = mode == "undo" && !by_owner && !immune;
        self.data().set(&format!("pa:{n}"), &json!({ "by": executor, "at": now, "undo": undo, "done": auto }));
        let mut out = Vec::new();
        let mut card =
            Card::new(Area::Moderation).title("⚠️ Dangerous permissions given").line(format!("<@{executor}> {what}."));
        if auto {
            out.extend(undo_actions(
                &undo,
                &format!("Undone by Good Boy: {executor} handed out dangerous permissions"),
            ));
            card = card
                .line(
                    "I undid it straight away, as this server asked. If it was meant, a staff member can put it back.",
                )
                .button(format!("pa:redo:{n}"), "Put it back", ButtonStyle::Plain);
        } else {
            if by_owner {
                card = card.line("It was the server owner. If they didn't mean to, their account may be stolen: undo it and tell them to change their password.");
            }
            card = card.button(format!("pa:undo:{n}"), "Undo it", ButtonStyle::Danger).button(
                format!("pa:ok:{n}"),
                "It's fine",
                ButtonStyle::Good,
            );
        }
        card = card.line(format!("-# <t:{}:f>", now / 1000));
        out.extend(crate::logs::to_log(self.settings, g, "shield", card));
        out
    }

    /// The buttons on a permission alert and on the check-up.
    pub fn button(&self, ev: &ButtonEvent, kind: &str, rest: &str) -> Vec<Action> {
        if kind == "sec" {
            if !self.may(&ev.member, SECURITY) {
                return refuse(SECURITY);
            }
            if let Some(what) = rest.strip_prefix("fix:") {
                return match self.fix(what, &ev.member.id, ev.at_ms) {
                    Ok(mut out) => {
                        out.insert(0, Action::Update { card: self.report_after(what, ev.at_ms) });
                        out
                    }
                    Err(e) => private(e),
                };
            }
            return vec![Action::Update { card: self.report(ev.at_ms) }];
        }
        if !self.may(&ev.member, SECURITY) {
            return refuse(SECURITY);
        }
        let (what, n) = rest.split_once(':').unwrap_or((rest, ""));
        let key = format!("pa:{n}");
        let Some(saved) = self.data().get(&key) else { return private("That alert is too old to act on.") };
        let executor = saved["by"].as_str().unwrap_or_default().to_string();
        let owner = self.dir.owner(self.guild);
        if ev.member.id == executor && owner.as_deref() != Some(executor.as_str()) {
            return private("Someone else on staff has to decide this one, since you made the change.");
        }
        let by = &ev.member.id;
        let (actions, said) = match what {
            "undo" => {
                (undo_actions(&saved["undo"], &format!("Undone by staff ({by})")), format!("↩️ <@{by}> undid it."))
            }
            "redo" => {
                (redo_actions(&saved["undo"], &format!("Put back by staff ({by})")), format!("✅ <@{by}> put it back."))
            }
            _ => (Vec::new(), format!("✅ <@{by}> said it's fine.")),
        };
        self.data().delete(&key);
        let mut out = vec![Action::Update {
            card: Card::new(Area::Moderation)
                .title("⚠️ Dangerous permissions given")
                .line(format!("<@{executor}> handed out dangerous permissions."))
                .line(said),
        }];
        out.extend(actions);
        out
    }

    /// The check-up again after a fix, counting that fix as done (Discord takes a moment to tell the bot).
    fn report_after(&self, fixed: &str, now: i64) -> Card {
        let card = self.report(now);
        let mut card = card;
        card.buttons.retain(|b| b.id != format!("sec:fix:{fixed}"));
        card.line(format!("-# ✅ {} fixed. Press Check again in a few seconds to see the new score.", fix_name(fixed)))
    }
}

/// A change in Discord's audit log that hands out power.
#[derive(Debug, Clone, PartialEq)]
pub enum PermChange {
    /// A role's permissions changed.
    RolePerms { role: String, old: u64, new: u64 },
    /// Roles were given to a member.
    RoleGiven { user: String, roles: Vec<String> },
    /// A bot was added to the server.
    BotAdded { bot: String },
}

fn undo_actions(undo: &Value, reason: &str) -> Vec<Action> {
    let s = |k: &str| undo[k].as_str().unwrap_or_default().to_string();
    match undo["kind"].as_str() {
        Some("perms") => {
            vec![Action::RolePerms { role: s("role"), perms: undo["old"].as_u64().unwrap_or(0), reason: reason.into() }]
        }
        Some("role") => vec![Action::Roles {
            user: s("user"),
            add: Vec::new(),
            remove: strings(&undo["roles"]),
            reason: reason.into(),
        }],
        Some("bot") => vec![Action::Kick { user: s("bot"), reason: reason.into(), case: 0 }],
        _ => Vec::new(),
    }
}
fn redo_actions(undo: &Value, reason: &str) -> Vec<Action> {
    let s = |k: &str| undo[k].as_str().unwrap_or_default().to_string();
    match undo["kind"].as_str() {
        Some("perms") => {
            vec![Action::RolePerms { role: s("role"), perms: undo["new"].as_u64().unwrap_or(0), reason: reason.into() }]
        }
        Some("role") => vec![Action::Roles {
            user: s("user"),
            add: strings(&undo["roles"]),
            remove: Vec::new(),
            reason: reason.into(),
        }],
        _ => Vec::new(),
    }
}
fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// The words on a fix button.
fn fix_name(id: &str) -> &'static str {
    match id {
        "everyone" => "@everyone",
        "verify" => "Verification",
        "filter" => "Pictures",
        "antinuke" => "Anti-nuke",
        "raid" => "Raids",
        "hacked" => "Hacked accounts",
        "perms" => "Permission alerts",
        "autolock" => "Auto lockdown",
        "scams" => "Scam links",
        "messages" => "Messages",
        "backup" => "Backup",
        _ => "Fix",
    }
}

/// Permission bits as plain words: "manage roles, ban members and ping @everyone".
pub fn perm_words(bits: u64) -> String {
    const NAMES: &[(u64, &str)] = &[
        (1 << 3, "do anything (Administrator)"),
        (1 << 5, "change the server's settings"),
        (1 << 28, "manage roles"),
        (1 << 4, "manage channels"),
        (1 << 2, "ban members"),
        (1 << 1, "kick members"),
        (1 << 29, "manage webhooks"),
        (1 << 17, "ping @everyone"),
        (1 << 13, "delete anyone's messages"),
        (1 << 30, "manage emojis and stickers"),
        (1 << 43, "manage events"),
    ];
    let words: Vec<&str> = NAMES.iter().filter(|(b, _)| bits & b != 0).map(|(_, w)| *w).collect();
    match words.len() {
        0 => "nothing risky".into(),
        1 => words[0].into(),
        n => format!("{} and {}", words[..n - 1].join(", "), words[n - 1]),
    }
}

/// A refusal that says what is needed and who can give it.
fn refuse(p: Perm) -> Vec<Action> {
    let line = format!("You don't have permission for that (`{}`).", p.key);
    private(perms::friendly(&line).unwrap_or(line))
}
