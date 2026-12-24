//! The dashboard's member list: everyone in a server, grouped by staff rank, and the staff actions on it (nickname,
//! roles, time out, kick, ban). Every change is checked against the Discord permissions of the person asking, the
//! same as if they did it in Discord: they need the permission, the member (and the role) must be below both their
//! own highest role and Good Boy's, and nobody can act on the server owner. Time outs, kicks and bans go through the
//! moderation commands, so they get a case number, a DM and the mod log like any other, marked "from the dashboard".

use crate::bot::Bot;
use crate::perms::{ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_GUILD, MANAGE_MESSAGES, MODERATE_MEMBERS};
use crate::{Action, CommandEvent, Member, Place};
use serde_json::{json, Value};

const MANAGE_ROLES: u64 = 1 << 28;
const MANAGE_NICKNAMES: u64 = 1 << 27;
const PAGE: usize = 100;
const MOST: usize = 20_000;

/// Who is using the dashboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Caller<'a> {
    /// The person who runs the bot (the app on their computer): they act with Good Boy's own rights.
    Owner,
    /// Someone signed in on the web dashboard, by Discord id: they act with their own rights in the server.
    User(&'a str),
}

impl Bot {
    /// The person asking, as a member of the server with their Discord permissions.
    fn caller(&self, guild: &str, who: Caller) -> Result<Member, String> {
        match who {
            Caller::Owner => Ok(Member {
                id: self.directory.bot_owner().or_else(|| self.directory.me()).unwrap_or_default(),
                name: "the bot's owner".into(),
                roles: self.directory.my_roles(guild),
                perms: ADMINISTRATOR,
                ..Default::default()
            }),
            Caller::User(id) => {
                let row = self.db.get().roster_list(guild, id, 1).unwrap_or_default().into_iter().find(|r| r.0 == id);
                let Some((id, name, avatar, bot, _, roles)) = row else {
                    return Err("You aren't in that server, so you can't manage its members.".into());
                };
                let perms = self.directory.power_of(guild, &id, &roles);
                Ok(Member { id, name, avatar, bot, perms, roles, ..Default::default() })
            }
        }
    }
    fn top_of(&self, guild: &str, roles: &[String]) -> i64 {
        roles.iter().filter_map(|r| self.directory.role(guild, r)).map(|r| r.position).max().unwrap_or(0)
    }
    fn rank_of(
        &self,
        guild: &str,
        id: &str,
        bot: bool,
        roles: &[String],
        perms: u64,
        mod_roles: &[String],
    ) -> &'static str {
        if self.directory.owner(guild).as_deref() == Some(id) {
            "owner"
        } else if bot {
            "bot"
        } else if perms & (ADMINISTRATOR | MANAGE_GUILD) != 0 {
            "admin"
        } else if perms & (KICK_MEMBERS | BAN_MEMBERS | MODERATE_MEMBERS | MANAGE_MESSAGES) != 0
            || roles.iter().any(|r| mod_roles.contains(r))
        {
            "mod"
        } else {
            "member"
        }
    }

    /// `rank`: all, staff (owner, admins and mods), members or bots. `cursor`: where the last page stopped.
    pub fn members_list(&self, guild: &str, q: &str, rank: &str, cursor: usize, who: Caller) -> Result<Value, String> {
        let me = self.caller(guild, who)?;
        let mod_roles = self.db.get().perm_roles(guild, "moderation.warn").unwrap_or_default();
        let rows = self.db.get().roster_list(guild, q, MOST).unwrap_or_default();
        let order = |r: &str| match r {
            "owner" => 0,
            "admin" => 1,
            "mod" => 2,
            "member" => 3,
            _ => 4,
        };
        let mut all: Vec<(&'static str, Value)> = rows
            .into_iter()
            .map(|(id, name, avatar, bot, joined, roles)| {
                let perms = self.directory.power_of(guild, &id, &roles);
                let r = self.rank_of(guild, &id, bot, &roles, perms, &mod_roles);
                (r, json!({ "id": id, "name": name, "nick": Value::Null, "avatar": avatar, "roles": roles, "rank": r, "joined_at": joined, "timed_out_until": Value::Null }))
            })
            .filter(|(r, _)| match rank {
                "staff" => matches!(*r, "owner" | "admin" | "mod"),
                "members" => *r == "member",
                "bots" => *r == "bot",
                _ => true,
            })
            .collect();
        all.sort_by_key(|(r, _)| order(r));
        let next = (all.len() > cursor + PAGE).then_some(cursor + PAGE);
        let members: Vec<Value> = all.into_iter().skip(cursor).take(PAGE).map(|(_, v)| v).collect();
        let mut roles: Vec<Value> = self
            .directory
            .all_role_facts(guild)
            .into_iter()
            .filter(|(id, _)| id != guild)
            .map(|(id, r)| json!({ "id": id, "name": r.name, "color": r.color, "position": r.position, "managed": r.managed }))
            .collect();
        roles.sort_by_key(|r| std::cmp::Reverse(r["position"].as_i64().unwrap_or(0)));
        let is_owner = self.directory.owner(guild).as_deref() == Some(me.id.as_str()) || who == Caller::Owner;
        let can = |bit: u64| is_owner || me.perms & (ADMINISTRATOR | bit) != 0;
        let top = if who == Caller::Owner {
            self.directory.my_top(guild).unwrap_or(0)
        } else {
            self.top_of(guild, &me.roles)
        };
        Ok(json!({
            "members": members,
            "roles": roles,
            "you": {
                "nick": can(MANAGE_NICKNAMES), "roles": can(MANAGE_ROLES), "timeout": can(MODERATE_MEMBERS),
                "kick": can(KICK_MEMBERS), "ban": can(BAN_MEMBERS), "top_position": top, "owner": is_owner,
            },
            "next": next,
        }))
    }

    /// Checks the caller may act on `user`, and gives both as members.
    fn may_touch(
        &self,
        guild: &str,
        who: Caller,
        user: &str,
        needs: u64,
        what: &str,
    ) -> Result<(Member, Member), String> {
        let me = self.caller(guild, who)?;
        let row = self.db.get().roster_list(guild, user, 1).unwrap_or_default().into_iter().find(|r| r.0 == user);
        let Some((id, name, avatar, bot, joined, roles)) = row else {
            return Err("That member isn't in the server anymore.".into());
        };
        let target = Member { id, name, avatar, bot, roles, joined_at: joined, ..Default::default() };
        let server_owner = self.directory.owner(guild);
        if server_owner.as_deref() == Some(user) {
            return Err("Nobody can do that to the server owner.".into());
        }
        if self.directory.me().as_deref() == Some(user) {
            return Err("Good Boy can't do that to itself.".into());
        }
        if user == me.id && who != Caller::Owner {
            return Err("You can't do that to yourself here.".into());
        }
        let is_owner = server_owner.as_deref() == Some(me.id.as_str()) || who == Caller::Owner;
        if !is_owner && me.perms & (ADMINISTRATOR | needs) == 0 {
            return Err(format!("You need the {what} permission in Discord to do that."));
        }
        let theirs = self.top_of(guild, &target.roles);
        if !is_owner && theirs >= self.top_of(guild, &me.roles) && theirs > 0 {
            return Err("That member's highest role is equal to or above yours.".into());
        }
        if self.directory.my_top(guild).is_some_and(|mine| theirs >= mine && theirs > 0) {
            return Err("That member's highest role is equal to or above Good Boy's. Drag Good Boy's role higher in Server Settings > Roles.".into());
        }
        Ok((me, target))
    }

    pub fn member_nick(
        &self,
        guild: &str,
        who: Caller,
        user: &str,
        nick: &str,
    ) -> Result<(Vec<Action>, String), String> {
        let (me, target) = self.may_touch(guild, who, user, MANAGE_NICKNAMES, "Manage Nicknames")?;
        let nick = nick.trim();
        if nick.chars().count() > 32 {
            return Err("Nicknames can be at most 32 characters.".into());
        }
        let said = if nick.is_empty() {
            format!("{}'s nickname is back to their own name.", target.name)
        } else {
            format!("{}'s nickname is now {nick}.", target.name)
        };
        let reason = format!("By {} ({}) from the dashboard", me.name, me.id);
        Ok((vec![Action::Nick { user: user.into(), nick: (!nick.is_empty()).then(|| nick.to_string()), reason }], said))
    }

    pub fn member_role(
        &self,
        guild: &str,
        who: Caller,
        user: &str,
        role: &str,
        add: bool,
    ) -> Result<(Vec<Action>, String), String> {
        let (me, target) = self.may_touch(guild, who, user, MANAGE_ROLES, "Manage Roles")?;
        let Some(facts) = self.directory.role(guild, role).filter(|_| role != guild) else {
            return Err("That role is gone.".into());
        };
        if facts.managed {
            return Err(format!(
                "**{}** belongs to a bot or a server subscription, so Discord doesn't let anyone give or take it.",
                facts.name
            ));
        }
        if who != Caller::Owner
            && self.directory.owner(guild).as_deref() != Some(me.id.as_str())
            && facts.position >= self.top_of(guild, &me.roles)
        {
            return Err("You can't give or take roles at or above your own highest role.".into());
        }
        if self.directory.my_top(guild).is_some_and(|mine| facts.position >= mine) {
            return Err(format!("**{}** is above Good Boy's role, so Good Boy can't give or take it. Drag Good Boy's role higher in Server Settings > Roles.", facts.name));
        }
        if facts.perms & ADMINISTRATOR != 0 && add && me.perms & ADMINISTRATOR == 0 && who != Caller::Owner {
            return Err("Only admins can hand out a role with Administrator.".into());
        }
        let reason = format!("By {} ({}) from the dashboard", me.name, me.id);
        let (add_list, remove) =
            if add { (vec![role.to_string()], Vec::new()) } else { (Vec::new(), vec![role.to_string()]) };
        let said = if add {
            format!("Gave {} the {} role.", target.name, facts.name)
        } else {
            format!("Took the {} role from {}.", facts.name, target.name)
        };
        Ok((vec![Action::Roles { user: user.into(), add: add_list, remove, reason }], said))
    }

    /// Time out (`minutes` 0 lifts it), kick or ban, through the moderation commands.
    #[allow(clippy::too_many_arguments)]
    pub fn member_punish(
        &self,
        guild: &str,
        who: Caller,
        user: &str,
        what: &str,
        minutes: i64,
        reason: &str,
        delete_days: i64,
    ) -> Result<(Vec<Action>, String), String> {
        let (needs, label) = match what {
            "timeout" => (MODERATE_MEMBERS, "Time Out Members"),
            "kick" => (KICK_MEMBERS, "Kick Members"),
            _ => (BAN_MEMBERS, "Ban Members"),
        };
        let (me, target) = self.may_touch(guild, who, user, needs, label)?;
        let reason = reason.trim();
        let reason = format!("{} (from the dashboard)", if reason.is_empty() { "No reason given" } else { reason });
        let mut args = std::collections::BTreeMap::new();
        args.insert("reason".to_string(), reason);
        let name = match what {
            "timeout" if minutes <= 0 => "untimeout",
            "timeout" => {
                args.insert("duration".into(), format!("{}m", minutes.min(40_320)));
                "timeout"
            }
            "kick" => "kick",
            _ => {
                args.insert("delete_days".into(), delete_days.clamp(0, 7).to_string());
                "ban"
            }
        };
        // the moderation command runs as the person asking: their permission, a case, the DM and the mod log
        let perms = if who == Caller::Owner { ADMINISTRATOR } else { me.perms };
        let ev = CommandEvent {
            guild: guild.into(),
            place: Place::channel(""),
            member: Member { perms, ..me },
            name: name.into(),
            target: Some(target.clone()),
            args,
            at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0),
            from_form: true,
            ..Default::default()
        };
        let out = self.on_command(&ev, &|_| None, &mut |lo, _| lo);
        // the answer the person would have seen in Discord becomes the dashboard's sentence
        let mut said = String::new();
        let mut rest = Vec::new();
        for a in out {
            match a {
                Action::Reply { card } | Action::FollowUp { card } => {
                    if said.is_empty() {
                        said = card
                            .lines
                            .iter()
                            .chain(card.title.iter())
                            .find(|l| !l.trim().is_empty() && !l.starts_with("-#"))
                            .cloned()
                            .unwrap_or_default();
                    }
                }
                other => rest.push(other),
            }
        }
        let acted = rest.iter().any(|a| matches!(a, Action::Kick { .. } | Action::Ban { .. } | Action::Timeout { .. }));
        if !acted {
            // refused, or waiting for a second staff member's approval: say what Discord would have said
            return if rest.is_empty() {
                Err(if said.is_empty() { "Good Boy didn't do it.".into() } else { said.replace("**", "") })
            } else {
                Ok((rest, said.replace("**", "")))
            };
        }
        let done = match name {
            "untimeout" => format!("Lifted {}'s timeout.", target.name),
            "timeout" => format!("Timed out {} for {}.", target.name, crate::card::count(minutes, "minute")),
            "kick" => format!("Kicked {}.", target.name),
            _ => format!("Banned {}.", target.name),
        };
        Ok((rest, done))
    }
}
