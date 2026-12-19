//! Server goals: staff set a goal ("Movie night", 50,000 coins); everyone chips in from their wallet, and when the
//! goal is reached it is announced and everyone who helped gets the goal's role. Then the pot starts again.

use crate::economy::Economy;
use crate::money::{parse_amount, MODULE};
use crate::store::Data;
use crate::{Action, Area, ButtonStyle, Card, Member};
use gb_data::Short;
use serde_json::{json, Value};

impl Economy<'_> {
    fn gdata(&self) -> Data<'_> {
        Data { db: self.db, guild: self.guild, module: MODULE }
    }
    /// The goal, if the server has one: (name, coins needed).
    pub fn goal(&self) -> Option<(String, i64)> {
        let name = self.settings.text(self.guild, MODULE, "goalName").filter(|n| !n.trim().is_empty())?;
        let need = self.settings.int(self.guild, MODULE, "goalCoins");
        (need > 0).then_some((name, need))
    }
    fn pot(&self) -> Value {
        self.gdata().get("goal").unwrap_or_else(|| json!({ "raised": 0, "by": {} }))
    }
    /// The goal's lines and button, added to the treasury card.
    pub fn goal_part(&self, card: Card, me: &Member) -> Card {
        let Some((name, need)) = self.goal() else { return card };
        let raised = self.pot()["raised"].as_i64().unwrap_or(0);
        let filled = ((raised as f64 / need as f64) * 16.0).round().clamp(0.0, 16.0) as usize;
        card.line(format!(
            "**🎯 Server goal: {name}**\n{}{} {} of {}",
            "▰".repeat(filled),
            "▱".repeat(16 - filled),
            self.money(raised),
            self.money(need)
        ))
        .button_with(format!("mpx:goal:{}:-", me.id), "Chip in", ButtonStyle::Good, Some("🎯".into()))
    }
    /// Chipping in: the coins leave the wallet for the goal; reaching it announces it and gives the role.
    pub fn chip_in(&self, me: &Member, raw: &str, now: i64) -> Vec<Action> {
        let private = |t: String| vec![Action::Reply { card: Card::new(Area::Money).line(t).private() }];
        let Some((name, need)) = self.goal() else { return private("This server has no goal right now.".into()) };
        let mut pot = self.pot();
        let raised = pot["raised"].as_i64().unwrap_or(0);
        let have = self.wallet(me).coins;
        let asked = match parse_amount(raw, Some(have), 1, i64::MAX) {
            Ok(n) => n,
            Err(no) => return private(no),
        };
        if asked > have {
            return private(format!("You only have {}.", self.money(have)));
        }
        // never more than the goal still needs
        let amount = asked.min(need - raised).max(1);
        match self.db.get().debit(self.guild, &me.id, amount, "server goal") {
            Ok(Ok(_)) => {}
            Ok(Err(Short::Only(h))) => return private(format!("You only have {}.", self.money(h))),
            Err(_) => return private("The wallet could not be changed just now. Try again in a moment.".into()),
        }
        let mine = pot["by"][&me.id].as_i64().unwrap_or(0) + amount;
        pot["by"][&me.id] = json!(mine);
        pot["raised"] = json!(raised + amount);
        let mut out = vec![Action::Reply {
            card: Card::new(Area::Money).line(format!(
                "🎯 <@{}> put {} toward **{name}**. {} to go!",
                me.id,
                self.money(amount),
                self.money((need - raised - amount).max(0))
            )),
        }];
        if raised + amount < need {
            self.gdata().set("goal", &pot);
            return out;
        }
        // reached: thank everyone, give the role, start a new pot
        let helpers: Vec<String> = pot["by"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        self.gdata().set(&format!("goalDone:{now}"), &json!({ "name": name, "coins": need, "by": pot["by"] }));
        self.gdata().set("goal", &json!({ "raised": 0, "by": {} }));
        let role = self.settings.text(self.guild, MODULE, "goalRole").filter(|r| !r.is_empty());
        if let Some(role) = &role {
            for id in &helpers {
                out.push(Action::Roles {
                    user: id.clone(),
                    add: vec![role.clone()],
                    remove: Vec::new(),
                    reason: format!("Helped reach the goal: {name}"),
                });
            }
        }
        let thanks = Card::new(Area::Money).title(format!("🎉 Goal reached: {name}")).line(format!(
            "{} members put in {} together. Thank you!{}",
            helpers.len(),
            self.money(need),
            role.map(|r| format!("\nEveryone who helped got <@&{r}>.")).unwrap_or_default()
        ));
        match self.settings.text(self.guild, MODULE, "goalChannel").filter(|c| !c.is_empty()) {
            Some(channel) => out.push(Action::Send { channel, card: thanks, ping: Vec::new(), roles: Vec::new() }),
            None => out.push(Action::Reply { card: thanks }),
        }
        out
    }
}
