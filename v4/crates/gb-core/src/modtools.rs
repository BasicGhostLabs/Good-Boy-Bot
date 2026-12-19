//! Extra moderation tools: per-moderator stats, quarantine (strip roles and hold someone in one role) and banning a
//! list of user ids at once after a raid.

use crate::logs;
use crate::moderation::{Mod, BAN, HISTORY, TIMEOUT};
use crate::perms;
use crate::{Action, Area, ButtonStyle, Card, CommandEvent, Member};
use serde_json::{json, Value};

fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::Moderation).line(text).private() }]
}
/// User ids in pasted text: anything 17 to 20 digits long, each once, at most 200.
pub fn ids_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in text.split(|c: char| !c.is_ascii_digit()) {
        if (17..=20).contains(&w.len()) && !out.iter().any(|o| o == w) {
            out.push(w.to_string());
        }
        if out.len() == 200 {
            break;
        }
    }
    out
}

impl Mod<'_> {
    /// `/modstats`: actions per moderator (or one moderator's), over the last N days.
    pub fn modstats(&self, ev: &CommandEvent) -> Vec<Action> {
        if !perms::allowed(self.db, self.guild, &ev.member, HISTORY) {
            return private(format!("You don't have permission for that (`{}`).", HISTORY.key));
        }
        let days = ev.args.get("days").and_then(|d| d.parse::<i64>().ok()).unwrap_or(30).clamp(1, 365);
        let since = ev.at_ms - days * 86_400_000;
        let one = ev.target.as_ref().map(|m| m.id.clone());
        let mut per: std::collections::BTreeMap<String, std::collections::BTreeMap<String, i64>> = Default::default();
        let mut automatic = 0;
        for (_, list) in
            self.db.get().data_list(self.guild, crate::moderation::MODULE, "hist:", 100_000).unwrap_or_default()
        {
            for e in list.as_array().into_iter().flatten().filter(|e| e["at"].as_i64().unwrap_or(0) >= since) {
                let kind = e["type"].as_str().unwrap_or("?").to_string();
                match e["modId"].as_str() {
                    Some(m) if one.as_deref().is_none_or(|o| o == m) => {
                        *per.entry(m.to_string()).or_default().entry(kind).or_default() += 1
                    }
                    None if one.is_none() => automatic += 1,
                    _ => {}
                }
            }
        }
        let mut rows: Vec<(String, i64, String)> = per
            .iter()
            .map(|(m, kinds)| {
                let total: i64 = kinds.values().sum();
                let parts: Vec<String> = kinds.iter().map(|(k, n)| format!("{n} {k}")).collect();
                (m.clone(), total, parts.join(" · "))
            })
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.1));
        let lines: Vec<String> =
            rows.iter().take(15).map(|(m, total, parts)| format!("<@{m}> · **{total}** · {parts}")).collect();
        let mut card = Card::new(Area::Moderation)
            .title(format!("Moderation · last {days} days"))
            .line(if lines.is_empty() { "No moderation actions in that time.".to_string() } else { lines.join("\n") });
        if automatic > 0 {
            card = card.line(format!("🤖 **{automatic}** automatic (AutoMod, the strike ladder, raid protection)"));
        }
        vec![Action::Reply { card: card.private() }]
    }

    /// `/quarantine`: takes a member's roles (kept to give back) and gives the quarantine role; again to let them out.
    pub fn quarantine(&self, ev: &CommandEvent) -> Vec<Action> {
        if !perms::allowed(self.db, self.guild, &ev.member, TIMEOUT) {
            return private(format!("You don't have permission for that (`{}`).", TIMEOUT.key));
        }
        let Some(who) = ev.target.as_ref() else { return private("Pick a member.") };
        let Some(role) =
            self.settings.text(self.guild, crate::moderation::MODULE, "quarantineRole").filter(|r| !r.is_empty())
        else {
            return private("Pick a quarantine role first (dashboard: Moderation > Quarantine role). Give it a channel only it can see, so quarantined members can still talk to staff.");
        };
        if let Some(why) = crate::modplus::hierarchy_problem(self.dir, self.guild, &ev.member, who) {
            return private(why);
        }
        let key = format!("quarantine:{}", who.id);
        let reason = ev
            .args
            .get("reason")
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| "No reason given".into());
        let held = self.data().get(&key);
        let (card, roles) = if let Some(h) = held {
            // let them out: their roles come back
            self.data().delete(&key);
            let back: Vec<String> = h["roles"]
                .as_array()
                .map(|a| a.iter().filter_map(|r| r.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            self.add_case("unquarantine", who, Some(&ev.member.id), &reason, None, ev.at_ms);
            (
                Card::new(Area::Moderation).line(format!(
                    "🔓 <@{}> is out of quarantine and has their {} role{} back.",
                    who.id,
                    back.len(),
                    if back.len() == 1 { "" } else { "s" }
                )),
                Action::Roles {
                    user: who.id.clone(),
                    add: back,
                    remove: vec![role],
                    reason: format!("Out of quarantine: {reason}"),
                },
            )
        } else {
            // roles the bot can't take (managed, or above its own) stay
            let top = self.dir.my_top(self.guild);
            let take: Vec<String> = who
                .roles
                .iter()
                .filter(|r| {
                    **r != role
                        && *r != self.guild
                        && self.dir.role(self.guild, r).is_none_or(|x| !x.managed && top.is_none_or(|t| x.position < t))
                })
                .cloned()
                .collect();
            self.data().set(&key, &json!({ "roles": take, "by": ev.member.id, "at": ev.at_ms, "reason": reason }));
            self.add_case("quarantine", who, Some(&ev.member.id), &reason, None, ev.at_ms);
            (Card::new(Area::Moderation).line(format!("🔒 <@{}> is in quarantine: {} role{} taken and kept to give back. Run `/quarantine` on them again to let them out.", who.id, take.len(), if take.len() == 1 { "" } else { "s" })),
             Action::Roles { user: who.id.clone(), add: vec![role], remove: take, reason: format!("Quarantine: {reason}") })
        };
        let mut out = vec![roles, Action::Reply { card: card.clone().private() }];
        if let Some(log) = logs::to_log(
            self.settings,
            self.guild,
            "alerts",
            card.line(format!("-# By <@{}> · {reason}", ev.member.id)),
        ) {
            out.push(log);
        }
        out
    }

    /// `/massban`: bans every user id pasted (after a confirm button).
    pub fn massban(&self, ev: &CommandEvent) -> Vec<Action> {
        if !perms::allowed(self.db, self.guild, &ev.member, BAN) {
            return private(format!("You don't have permission for that (`{}`).", BAN.key));
        }
        let ids = ids_in(ev.args.get("ids").map(String::as_str).unwrap_or(""));
        if ids.is_empty() {
            return private("Paste the user ids to ban (separated by spaces, commas or new lines).");
        }
        let reason = ev
            .args
            .get("reason")
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| "Raid cleanup".into());
        let token = format!("{}", ev.at_ms);
        self.data().set(
            &format!("massban:{token}"),
            &json!({ "ids": ids, "by": ev.member.id, "reason": reason, "exp": ev.at_ms + 15 * 60_000 }),
        );
        let card = Card::new(Area::Moderation)
            .title(format!("Ban {} users?", ids.len()))
            .line(format!(
                "Reason: {reason}\n{}",
                ids.iter().take(20).map(|i| format!("`{i}`")).collect::<Vec<_>>().join(" ")
            ))
            .line(if ids.len() > 20 { format!("…and {} more.", ids.len() - 20) } else { String::new() })
            .button(format!("mban:yes:{token}"), "Ban them all", ButtonStyle::Danger)
            .button(format!("mban:no:{token}"), "Cancel", ButtonStyle::Plain)
            .private();
        vec![Action::Reply { card }]
    }
    pub fn massban_press(&self, member: &Member, rest: &str, now: i64) -> Vec<Action> {
        let (what, token) = rest.split_once(':').unwrap_or((rest, ""));
        let key = format!("massban:{token}");
        let Some(job) = self
            .data()
            .get(&key)
            .filter(|j| j["by"].as_str() == Some(member.id.as_str()) && j["exp"].as_i64().unwrap_or(0) >= now)
        else {
            return private("That confirmation expired or belongs to someone else. Run `/massban` again.");
        };
        self.data().delete(&key);
        if what != "yes" {
            return vec![Action::Update { card: Card::new(Area::Moderation).line("Canceled. Nobody was banned.") }];
        }
        if !perms::allowed(self.db, self.guild, member, BAN) {
            return private(format!("You don't have permission for that (`{}`).", BAN.key));
        }
        let reason = job["reason"].as_str().unwrap_or("Raid cleanup").to_string();
        let ids: Vec<String> = job["ids"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        let mut out = vec![Action::Update {
            card: Card::new(Area::Moderation).line(format!("🔨 Banning {} users…", ids.len())),
        }];
        for id in &ids {
            let case = self.add_case(
                "ban",
                &Member { id: id.clone(), ..Default::default() },
                Some(&member.id),
                &format!("Mass ban: {reason}"),
                None,
                now,
            );
            out.push(Action::Ban {
                user: id.clone(),
                reason: format!("Mass ban by {}: {reason}", member.name),
                delete_days: 1,
                case: case["id"].as_i64().unwrap_or(0),
            });
        }
        if let Some(log) = logs::to_log(
            self.settings,
            self.guild,
            "bans",
            Card::new(Area::Moderation)
                .title(format!("Mass ban: {} users", ids.len()))
                .line(format!("By <@{}> · {reason}", member.id)),
        ) {
            out.push(log);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ids_from_pasted_text() {
        assert_eq!(
            super::ids_in("123456789012345678, <@223456789012345678>\n123456789012345678 42 abc"),
            vec!["123456789012345678", "223456789012345678"]
        );
    }
}
