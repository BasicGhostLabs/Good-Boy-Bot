//! New members: a welcome DM, welcome messages picked at random, and a new-member checklist (verify, pick roles,
//! introduce yourself) with a role at the end.

use crate::welcome::{fill, Members};
use crate::{Action, Area, Card, Member};
use serde_json::{json, Value};

/// (step, what it says)
const STEPS: &[(&str, &str)] =
    &[("verify", "Verify yourself"), ("roles", "Pick your roles from a role menu"), ("intro", "Introduce yourself")];

impl Members<'_> {
    /// The welcome message: the main one, or one of the extra ones, picked at random.
    pub fn welcome_text(&self, member: &Member, now: i64) -> String {
        let mut all: Vec<String> = self.text("welcomeMessage").into_iter().collect();
        all.extend(
            self.settings
                .list(self.guild, crate::welcome::MODULE, "welcomeExtra")
                .into_iter()
                .filter(|m| !m.trim().is_empty()),
        );
        if all.is_empty() {
            return String::new();
        }
        let pick = (member.id.bytes().fold(now as u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64))
            % all.len() as u64) as usize;
        all[pick].replace("\\n", "\n")
    }
    /// The checklist steps this server uses (a step needs its feature set up).
    pub fn checklist_steps(&self) -> Vec<&'static (&'static str, &'static str)> {
        if self.text("checklistRole").is_none() {
            return Vec::new();
        }
        let has_menus =
            !self.db.get().data_list(self.guild, crate::roles::MODULE, "menu:", 1).unwrap_or_default().is_empty();
        STEPS
            .iter()
            .filter(|(k, _)| match *k {
                "verify" => self.text("verificationRole").is_some(),
                "roles" => has_menus,
                "intro" => self.text("introChannel").is_some(),
                _ => false,
            })
            .collect()
    }
    /// The welcome DM for a new member (with the checklist when there is one).
    pub fn welcome_dm(&self, member: &Member, count: Option<u64>) -> Option<Action> {
        if member.bot {
            return None;
        }
        let text = self.text("welcomeDm").map(|t| fill(&t.replace("\\n", "\n"), member, self.server, count));
        let steps = self.checklist_steps();
        if text.is_none() && steps.is_empty() {
            return None;
        }
        let mut card = Card::new(Area::General).title(format!("Welcome to {}!", self.server));
        if let Some(t) = text {
            card = card.line(t);
        }
        if !steps.is_empty() {
            let role = self
                .text("checklistRole")
                .and_then(|r| self.dir.role(self.guild, &r))
                .map(|r| format!(" and get the **{}** role", r.name))
                .unwrap_or_default();
            card = card.line(format!(
                "**Getting started**{role}:\n{}",
                steps.iter().map(|(_, s)| format!("▫️ {s}")).collect::<Vec<_>>().join("\n")
            ));
        }
        Some(Action::Dm { user: member.id.clone(), card, or_in: None })
    }
    /// A member did one of the checklist steps. Gives the role (and says so) when every step is done.
    pub fn checklist_done(&self, member: &Member, step: &str) -> Vec<Action> {
        let steps = self.checklist_steps();
        if !steps.iter().any(|(k, _)| *k == step) {
            return Vec::new();
        }
        let key = format!("checklist:{}", member.id);
        let mut have = self.data().get(&key).unwrap_or_else(|| json!({ "done": [] }));
        if have["finished"].as_bool() == Some(true) {
            return Vec::new();
        }
        if !have["done"].as_array().is_some_and(|d| d.iter().any(|x| x == step)) {
            if let Some(d) = have["done"].as_array_mut() {
                d.push(json!(step));
            }
        }
        let done: Vec<&str> =
            have["done"].as_array().map(|d| d.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let all = steps.iter().all(|(k, _)| done.contains(k));
        let mut out = Vec::new();
        if all {
            have["finished"] = json!(true);
            if let Some(role) = self.text("checklistRole") {
                out.push(Action::Roles {
                    user: member.id.clone(),
                    add: vec![role.clone()],
                    remove: Vec::new(),
                    reason: "Finished the new-member checklist".into(),
                });
                out.push(Action::Dm {
                    user: member.id.clone(),
                    card: Card::new(Area::General).line(format!(
                        "🎉 You finished the getting-started list in **{}** and got <@&{role}>. Have fun!",
                        self.server
                    )),
                    or_in: None,
                });
            }
        }
        self.data().set(&key, &have);
        out
    }
}
