//! Levels seasons and prestige.
//!
//! A season ends (by hand, or on the 1st of each month or quarter): the top members are saved and announced, the
//! winners get the season role, and everyone's XP starts over. Nothing is lost: what a member had is added to their
//! all-time XP. Prestige is a member's own choice: once they reach the server's prestige level, a button on their
//! rank card starts them over at level 0 with one more prestige star.

use crate::community::Community;
use crate::levels::{self, MODULE};
use crate::perms;
use crate::store::Data;
use crate::{Action, Area, ButtonEvent, ButtonStyle, Card, Member};
use gb_data::level_of;
use serde_json::{json, Value};

fn private(text: impl Into<String>) -> Action {
    Action::Reply { card: Card::new(Area::General).line(text).private() }
}
/// The first moment of the month after `ms` (UTC), `months` months on.
pub fn next_start(ms: i64, months: i64) -> i64 {
    let (y, m, _) = crate::time::civil(ms.div_euclid(86_400_000));
    // monthly: the 1st of next month; quarterly: the 1st of the next quarter (Jan, Apr, Jul, Oct)
    let first = if months == 3 { ((m - 1) / 3) * 3 + 1 } else { m };
    let total = y * 12 + (first - 1) + months;
    crate::time::days_from_civil(total.div_euclid(12), total.rem_euclid(12) + 1, 1) * 86_400_000
}

impl Community<'_> {
    fn sdata(&self) -> Data<'_> {
        Data { db: self.db, guild: self.guild, module: MODULE }
    }
    /// The season running now: (number, started at).
    pub fn season(&self) -> (i64, i64) {
        let s = self.sdata().get("season").unwrap_or(Value::Null);
        (s["n"].as_i64().unwrap_or(1), s["start"].as_i64().unwrap_or(0))
    }
    fn months(&self) -> Option<i64> {
        match self.settings.text(self.guild, MODULE, "seasonEvery").as_deref() {
            Some("monthly") => Some(1),
            Some("quarterly") => Some(3),
            _ => None,
        }
    }
    /// When the running season ends by itself, if seasons are automatic.
    pub fn season_ends(&self, now: i64) -> Option<i64> {
        let months = self.months()?;
        let (_, start) = self.season();
        Some(next_start(if start > 0 { start } else { now }, months))
    }
    /// Every minute: ends the season when its time is up.
    pub fn season_due(&self, now: i64) -> Vec<Action> {
        let Some(months) = self.months() else { return Vec::new() };
        let (n, start) = self.season();
        if start == 0 {
            // seasons were just switched on: this one started now
            self.sdata().set("season", &json!({ "n": n, "start": now }));
            return Vec::new();
        }
        if now < next_start(start, months) {
            return Vec::new();
        }
        self.season_end(None, now)
    }
    /// Ends the season: saves and announces the winners, moves the season role, and starts everyone over.
    pub fn season_end(&self, by: Option<&Member>, now: i64) -> Vec<Action> {
        let g = self.guild;
        let (n, _) = self.season();
        let winners = self.settings.int(g, MODULE, "seasonWinners").clamp(1, 10) as usize;
        let top = self.db.get().top_xp(g, winners).unwrap_or_default();
        let top: Vec<(String, i64)> = top.into_iter().filter(|(_, xp)| *xp > 0).collect();
        // everyone's XP starts over; it is kept in their all-time XP
        let members = self.db.get().data_list(g, MODULE, "user:", 1_000_000).unwrap_or_default();
        let store = self.db.get();
        for (key, rec) in members {
            let Value::Object(mut rec) = rec else { continue };
            let xp = rec.get("xp").and_then(Value::as_i64).unwrap_or(0);
            if xp == 0 {
                continue;
            }
            let all = rec.get("allTimeXp").and_then(Value::as_i64).unwrap_or(0);
            rec.insert("allTimeXp".into(), json!(all + xp));
            rec.insert("xp".into(), json!(0));
            let _ = store.data_set(g, MODULE, &key, &Value::Object(rec));
        }
        drop(store);
        self.sdata().set(
            &format!("seasonResult:{n}"),
            &json!({ "n": n, "end": now, "top": top, "by": by.map(|m| m.id.clone()) }),
        );
        self.sdata().set("season", &json!({ "n": n + 1, "start": now }));
        let medals = ["🥇", "🥈", "🥉"];
        let lines: Vec<String> = top
            .iter()
            .enumerate()
            .map(|(i, (id, xp))| {
                format!(
                    "{} <@{id}> · level {} · {xp} XP",
                    medals.get(i).map(|m| m.to_string()).unwrap_or_else(|| format!("**{}.**", i + 1)),
                    level_of(*xp).level
                )
            })
            .collect();
        let mut out = Vec::new();
        // last season's winners give the role back; this season's get it
        if let Some(role) = self.settings.text(g, MODULE, "seasonRole").filter(|r| !r.is_empty()) {
            let before = self
                .sdata()
                .get("seasonRoleHolders")
                .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
                .unwrap_or_default();
            let now_ids: Vec<String> = top.iter().map(|(id, _)| id.clone()).collect();
            for id in before.iter().filter(|id| !now_ids.contains(id)) {
                out.push(Action::Roles {
                    user: id.clone(),
                    add: Vec::new(),
                    remove: vec![role.clone()],
                    reason: format!("Season {n} ended"),
                });
            }
            for id in now_ids.iter().filter(|id| !before.contains(id)) {
                out.push(Action::Roles {
                    user: id.clone(),
                    add: vec![role.clone()],
                    remove: Vec::new(),
                    reason: format!("Season {n} winner"),
                });
            }
            self.sdata().set("seasonRoleHolders", &json!(now_ids));
        }
        let channel =
            self.settings.text(g, MODULE, "seasonChannel").or_else(|| self.settings.text(g, MODULE, "levelUpChannel"));
        let card = Card::new(Area::General).title(format!("🏁 Season {n} is over"))
            .line(if lines.is_empty() { "Nobody earned XP this season.".to_string() } else { lines.join("\n") })
            .line(format!("**Season {}** starts now. Everyone is back to level 0, and last season's XP is kept in their all-time total.", n + 1));
        if let Some(channel) = channel {
            out.push(Action::Send { channel, card: card.clone(), ping: Vec::new(), roles: Vec::new() });
        }
        if by.is_some() {
            out.insert(
                0,
                Action::Update {
                    card: Card::new(Area::General).line(format!("✅ Season {n} ended. Season {} has started.", n + 1)),
                },
            );
        }
        out
    }
    /// `/xp season`: end the season now (asks first) or see past seasons.
    pub fn season_command(&self, sub: &str, now: i64) -> Vec<Action> {
        let (n, start) = self.season();
        if sub == "season history" {
            let mut past = self.db.get().data_list(self.guild, MODULE, "seasonResult:", 1000).unwrap_or_default();
            past.sort_by_key(|(_, v)| std::cmp::Reverse(v["n"].as_i64().unwrap_or(0)));
            let lines: Vec<String> = past
                .iter()
                .take(10)
                .map(|(_, v)| {
                    let top: Vec<String> = v["top"]
                        .as_array()
                        .map(|a| a.iter().take(3).filter_map(|w| w[0].as_str().map(|id| format!("<@{id}>"))).collect())
                        .unwrap_or_default();
                    format!(
                        "**Season {}** · ended <t:{}:d> · {}",
                        v["n"].as_i64().unwrap_or(0),
                        v["end"].as_i64().unwrap_or(0) / 1000,
                        if top.is_empty() { "no winners".into() } else { top.join(", ") }
                    )
                })
                .collect();
            let ends = self
                .season_ends(now)
                .map(|e| format!("ends <t:{}:R>", e / 1000))
                .unwrap_or_else(|| "ends when staff end it".into());
            let started = if start > 0 { format!("started <t:{}:d>, ", start / 1000) } else { String::new() };
            return vec![Action::Reply {
                card: Card::new(Area::General)
                    .title("Seasons")
                    .line(format!("**Season {n}** {started}{ends}."))
                    .line(if lines.is_empty() { "No season has ended yet.".to_string() } else { lines.join("\n") })
                    .private(),
            }];
        }
        let card = Card::new(Area::General).title(format!("End season {n}?"))
            .line("The top members are announced and everyone's XP goes back to 0 (it is kept in their all-time XP). This can't be undone.")
            .button("lvl:season-end", "End the season", ButtonStyle::Danger)
            .button("lvl:cancel", "Cancel", ButtonStyle::Plain)
            .private();
        vec![Action::Reply { card }]
    }
    /// The server's prestige level (None: prestige is off).
    pub fn prestige_at(&self) -> Option<u32> {
        let l = self.settings.int(self.guild, MODULE, "prestigeLevel");
        (l > 0).then_some(l as u32)
    }
    /// The level buttons: prestige, ending a season, leaderboard pages.
    pub fn level_button(&self, ev: &ButtonEvent, now: i64) -> Vec<Action> {
        let mut parts = ev.id.splitn(3, ':').skip(1);
        let (what, rest) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        match what {
            "cancel" => vec![Action::Update { card: Card::new(Area::General).line("Canceled. Nothing was changed.") }],
            "season-end" => {
                if !perms::allowed(self.db, self.guild, &ev.member, crate::community::MANAGE) {
                    return vec![crate::community::denied(crate::community::MANAGE)];
                }
                self.season_end(Some(&ev.member), now)
            }
            "prestige" | "prestige-yes" => {
                if rest != ev.member.id {
                    return vec![private("Only they can press that. Open your own card with `/rank`.")];
                }
                let Some(at) = self.prestige_at() else {
                    return vec![private("Prestige is switched off on this server.")];
                };
                let rec = self
                    .db
                    .get()
                    .data_get(self.guild, MODULE, &format!("user:{rest}"))
                    .ok()
                    .flatten()
                    .unwrap_or(Value::Null);
                let xp = rec["xp"].as_i64().unwrap_or(0);
                let stars = rec["prestige"].as_i64().unwrap_or(0);
                if level_of(xp).level < at {
                    return vec![private(format!("You can prestige at level **{at}**."))];
                }
                if what == "prestige" {
                    let card = Card::new(Area::General).title(format!("Prestige {}?", stars + 1))
                        .line(format!("You go back to level 0 and get prestige star **{}**. Your XP is kept in your all-time total.", stars + 1))
                        .button(format!("lvl:prestige-yes:{rest}"), "Prestige", ButtonStyle::Good)
                        .button("lvl:cancel", "Not yet", ButtonStyle::Plain)
                        .private();
                    return vec![Action::Reply { card }];
                }
                levels::grant(self.db, self.guild, rest, |rec| {
                    let all = rec.get("allTimeXp").and_then(Value::as_i64).unwrap_or(0);
                    rec.insert("allTimeXp".into(), json!(all + xp));
                    rec.insert("prestige".into(), json!(stars + 1));
                    Some(-xp)
                });
                let mut out = vec![Action::Update {
                    card: Card::new(Area::General)
                        .line(format!("⭐ You're now prestige **{}**. Back to level 0, let's go!", stars + 1)),
                }];
                if let Some(channel) = self.settings.text(self.guild, MODULE, "levelUpChannel") {
                    out.push(Action::Send {
                        channel,
                        card: Card::new(Area::General).line(format!(
                            "⭐ **{}** reached prestige **{}**!",
                            ev.member.name,
                            stars + 1
                        )),
                        ping: Vec::new(),
                        roles: Vec::new(),
                    });
                }
                out
            }
            "page" => {
                let (board, page) = rest.split_once(':').unwrap_or(("xp", "1"));
                let page = page.parse::<usize>().unwrap_or(1).max(1);
                vec![Action::Update { card: self.board_card(gb_data::community::Board::parse(board), page) }]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::next_start;
    fn at(y: i64, m: i64, d: i64) -> i64 {
        crate::time::days_from_civil(y, m, d) * 86_400_000
    }
    #[test]
    fn season_boundaries() {
        assert_eq!(next_start(at(2026, 12, 19) + 5000, 1), at(2027, 1, 1));
        assert_eq!(next_start(at(2027, 1, 1), 1), at(2027, 2, 1));
        assert_eq!(next_start(at(2026, 11, 3), 3), at(2027, 1, 1));
        assert_eq!(next_start(at(2027, 1, 1), 3), at(2027, 4, 1));
    }
}
