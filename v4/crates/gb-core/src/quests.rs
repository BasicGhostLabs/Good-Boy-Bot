//! Daily quests: three small goals a day for each member ("send 20 messages", "play 3 games"), paid in coins, with a
//! bonus for finishing all three. Which three is the same all day for a member and changes at midnight (UTC).

use crate::economy::Economy;
use crate::money::MODULE;
use crate::store::Data;
use crate::{Area, ButtonStyle, Card, Member};
use serde_json::{json, Value};

/// (id, what to do, how many, share of the reward: 1 = the full quest reward)
pub const POOL: &[(&str, &str, i64, f64)] = &[
    ("chat", "Send {n} messages", 20, 1.0),
    ("chat_big", "Send {n} messages", 50, 2.0),
    ("react", "React to {n} messages", 5, 0.75),
    ("daily", "Claim your /daily", 1, 0.5),
    ("game", "Play {n} games (slots, blackjack, coinflip...)", 3, 1.25),
    ("fish", "Go fishing {n} times", 3, 1.0),
    ("work", "Do /work {n} times", 2, 1.0),
    ("rep", "Give someone reputation", 1, 0.75),
];
/// Messages closer together than this count once, so spamming can't finish a quest.
const CHAT_GAP_MS: i64 = 15_000;

fn day(ms: i64) -> i64 {
    ms.div_euclid(86_400_000)
}
fn mix(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
    x ^ (x >> 33)
}
/// Today's three quests for a member (never two of the same kind of thing).
pub fn todays(user: &str, now: i64) -> Vec<&'static (&'static str, &'static str, i64, f64)> {
    let seed = user.bytes().fold(day(now) as u64, |h, b| mix(h ^ b as u64));
    let mut picked: Vec<&(&str, &str, i64, f64)> = Vec::new();
    let mut n = seed;
    while picked.len() < 3 {
        n = mix(n.wrapping_add(0x9e3779b97f4a7c15));
        let q = &POOL[(n % POOL.len() as u64) as usize];
        let family = |id: &str| id.split('_').next().unwrap_or(id).to_string();
        if !picked.iter().any(|p| family(p.0) == family(q.0)) {
            picked.push(q);
        }
    }
    picked
}

impl Economy<'_> {
    fn qdata(&self) -> Data<'_> {
        Data { db: self.db, guild: self.guild, module: MODULE }
    }
    /// Coins for one quest (0: quests are off).
    fn quest_reward(&self) -> i64 {
        self.settings.int(self.guild, MODULE, "questReward").max(0)
    }
    fn quest_state(&self, user: &str, now: i64) -> Value {
        let s = self.qdata().get(&format!("quest:{user}")).unwrap_or(Value::Null);
        if s["day"].as_i64() == Some(day(now)) {
            s
        } else {
            json!({ "day": day(now), "progress": {}, "done": [] })
        }
    }
    /// Something a quest counts happened. Pays any quest it finishes; returns true when one was finished.
    pub fn quest_bump(&self, who: &Member, kind: &str, now: i64) -> bool {
        let reward = self.quest_reward();
        if reward == 0 || who.bot {
            return false;
        }
        let mut s = self.quest_state(&who.id, now);
        if kind == "chat" {
            if now - s["lastChat"].as_i64().unwrap_or(0) < CHAT_GAP_MS {
                return false;
            }
            s["lastChat"] = json!(now);
        }
        let mine = todays(&who.id, now);
        let mut finished = false;
        let mut changed = kind == "chat";
        for (id, _, need, share) in mine.iter().copied().filter(|q| q.0.split('_').next() == Some(kind)) {
            let done = s["done"].as_array().is_some_and(|d| d.iter().any(|x| x == id));
            if done {
                continue;
            }
            let have = s["progress"][id].as_i64().unwrap_or(0) + 1;
            s["progress"][id] = json!(have);
            changed = true;
            if have >= *need {
                if let Some(d) = s["done"].as_array_mut() {
                    d.push(json!(id));
                }
                self.credit(&who.id, ((reward as f64) * share).round() as i64, "Daily quest");
                finished = true;
                if s["done"].as_array().map_or(0, Vec::len) == 3 {
                    self.credit(&who.id, reward * 2, "All daily quests");
                }
            }
        }
        if changed {
            self.qdata().set(&format!("quest:{}", who.id), &s);
        }
        finished
    }
    /// The quest card: today's three, how far along, and what they pay.
    pub fn quests_card(&self, who: &Member, now: i64) -> Card {
        let reward = self.quest_reward();
        if reward == 0 {
            return Card::new(Area::Money).line("Daily quests are switched off on this server.").private();
        }
        let s = self.quest_state(&who.id, now);
        let lines: Vec<String> = todays(&who.id, now)
            .iter()
            .map(|(id, what, need, share)| {
                let have = s["progress"][*id].as_i64().unwrap_or(0).min(*need);
                let done = s["done"].as_array().is_some_and(|d| d.iter().any(|x| x == *id));
                format!(
                    "{} {} · **{have}/{need}** · {}",
                    if done { "✅" } else { "▫️" },
                    what.replace("{n}", &need.to_string()),
                    self.money(((reward as f64) * share).round() as i64)
                )
            })
            .collect();
        let next = (day(now) + 1) * 86_400_000;
        Card::new(Area::Money)
            .title("📜 Today's quests")
            .line(lines.join("\n"))
            .line(format!(
                "Finish all three for a bonus of {}.\n-# New quests <t:{}:R>.",
                self.money(reward * 2),
                next / 1000
            ))
            .button("econ:daily", "Daily", ButtonStyle::Plain)
            .private()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_different_quests_that_stay_all_day() {
        let a = todays("123456789012345678", 1_800_000_000_000);
        assert_eq!(a.len(), 3);
        assert_eq!(a, todays("123456789012345678", 1_800_000_000_000 + 1000));
        let fam: std::collections::BTreeSet<&str> = a.iter().map(|q| q.0.split('_').next().unwrap()).collect();
        assert_eq!(fam.len(), 3);
        let days: std::collections::BTreeSet<Vec<&str>> = (0..10)
            .map(|d| todays("123456789012345678", 1_800_000_000_000 + d * 86_400_000).iter().map(|q| q.0).collect())
            .collect();
        assert!(days.len() > 3, "quests change from day to day");
    }
}
