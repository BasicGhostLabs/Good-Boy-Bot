//! /server move: a server leaves a shared Good Boy for a bot of its own. The data itself is copied by gb-data
//! (`export_server` / `import_server`); this is what the bots say and do around it.

use crate::bot::Bot;
use crate::{tickets, Action, Area, Card};
use serde_json::Value;

impl Bot {
    /// Drops everything held in memory for a server (its data was just replaced or removed).
    fn forget_held(&self, guild: &str) {
        self.settings.forget_guild(guild);
    }

    /// The old bot made a code: what the admin is shown.
    pub fn move_code_card(code: &str) -> Card {
        Card::new(Area::General).title("📦 Moving this server")
            .line(format!("Your code: **`{code}`**"))
            .line("1. Add your own Good Boy to this server (hosting, or the app on your PC).\n2. Run **`/server move`** on the new bot and put this code in the **code** box.\n3. Everything comes across: settings, levels, coins, warnings, tickets and the rest.")
            .line("-# The code works once, for an hour. Only you can see it. Once your new bot has the data, I delete my copy and leave the server by myself.")
            .private()
    }

    /// The new bot just brought a server's data in. Ticket panels are posted again from this bot (a bot can't press
    /// another bot's buttons); the rest of what the old bot posted is listed for the admin.
    pub fn moved_in(&self, guild: &str, rows: usize) -> (Card, Vec<Action>) {
        self.forget_held(guild);
        let mut out = Vec::new();
        let t = self.tickets(guild);
        let panels: Vec<Value> = self
            .db
            .get()
            .data_get(guild, tickets::MODULE, "panels")
            .ok()
            .flatten()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let _ = self.db.get().data_set(guild, tickets::MODULE, "panels", &Value::Array(Vec::new()));
        let mut reposted = 0;
        for p in &panels {
            let Some(channel) = p["channel"].as_str() else { continue };
            let text = self
                .db
                .get()
                .data_get(guild, tickets::MODULE, &format!("panelText:{channel}"))
                .ok()
                .flatten()
                .unwrap_or(Value::Null);
            let posted: Vec<Action> = t
                .post_panel(channel, text["title"].as_str(), text["description"].as_str())
                .into_iter()
                .filter(|a| matches!(a, Action::Post { .. }))
                .collect();
            if !posted.is_empty() {
                reposted += 1;
            }
            out.extend(posted);
        }
        let mut card = Card::new(Area::General).title("📦 Server moved in")
            .line(format!("Everything came across ({rows} saved things): settings, features, levels, coins, warnings, tickets and the rest. The old bot deletes its copy and leaves by itself."));
        if reposted > 0 {
            card = card.line(format!(
                "I posted your {reposted} ticket panel{} again, from me.",
                if reposted == 1 { "" } else { "s" }
            ));
        }
        card = card.line("Buttons the old bot posted only work while it's here. Post these again from me if you use them: role menus (`/roles rolemenu`), the verify button (`/server verify`), giveaways still running (`/staff giveaway`), and voice room panels (`/server voicehub`). You can delete the old ones.");
        (card.private(), out)
    }

    /// The old bot: the server's data was fetched by its new bot, so this copy goes.
    pub fn moved_out(&self, guild: &str) -> Result<usize, String> {
        let n = self.db.get().forget_server(guild).map_err(|e| e.to_string())?;
        self.forget_held(guild);
        Ok(n)
    }
}
