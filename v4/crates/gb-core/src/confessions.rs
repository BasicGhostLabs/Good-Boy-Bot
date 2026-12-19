//! Confessions: members post anonymously (`/confess`), others answer anonymously with a button. Staff can have
//! confessions wait for approval first, and a staff log can keep who sent each one (members are told when it does).
//! Data: `n` (the last number), `c:<n>` (each confession), `block:<user>`, `cd:<user>` (cooldown).

use crate::bot::{CommandSpec, Opt, Takes};
use crate::perms::{self, Level, Perm};
use crate::settings::Fallback;
use crate::store::Data;
use crate::{Action, Area, ButtonEvent, ButtonStyle, Card, CommandEvent, Db, Def, Field, FormEvent, Kind, Settings};
use serde_json::json;

pub const MODULE: &str = "confessions";
pub const MANAGE: Perm = Perm { key: "confessions.manage", level: Level::Moderator(None) };
pub static SETTINGS: &[Def] = &[
    Def { key: "channel", label: "Where confessions are posted", kind: Kind::Channel, default: Fallback::None },
    Def { key: "staffChannel", label: "Staff channel: confessions waiting for approval, and who sent each one (leave empty to keep senders unknown)", kind: Kind::Channel, default: Fallback::None },
    Def { key: "approveFirst", label: "Staff approve each confession before it is posted (needs the staff channel)", kind: Kind::Toggle, default: Fallback::Bool(false) },
    Def { key: "cooldownMinutes", label: "Minutes between a member's confessions", kind: Kind::Number { min: 0, max: 1440 }, default: Fallback::Int(5) },
];
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "confess",
    about: "Post an anonymous confession",
    module: MODULE,
    options: &[Opt {
        name: "text",
        about: "What you want to say (empty = a popup)",
        takes: Takes::Text,
        required: false,
    }],
    subs: &[],
}];

fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::General).line(text).private() }]
}
fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max.saturating_sub(1)).collect::<String>())
    }
}
fn form(id: &str, title: &str, label: &str) -> Action {
    Action::Form {
        id: id.into(),
        title: title.into(),
        fields: vec![Field {
            id: "text".into(),
            label: label.into(),
            long: true,
            required: true,
            max: 1500,
            ..Default::default()
        }],
    }
}
fn public_card(n: i64, text: &str, reply_to: Option<i64>) -> Card {
    let title = match reply_to {
        Some(to) => format!("↪️ Anonymous reply to confession #{to}"),
        None => format!("🤫 Confession #{n}"),
    };
    let mut c = Card::new(Area::General).title(title).line(short(text, 1500));
    c.accent = Some(0x9b59b6);
    c.button_with(
        format!("conf:reply:{}", reply_to.unwrap_or(n)),
        "Reply anonymously",
        ButtonStyle::Plain,
        Some("💬".into()),
    )
    .button_with("conf:new", "Confess", ButtonStyle::Plain, Some("🤫".into()))
}

pub struct Confessions<'a> {
    pub db: &'a Db,
    pub settings: &'a Settings,
    pub guild: &'a str,
}
impl Confessions<'_> {
    fn data(&self) -> Data<'_> {
        Data { db: self.db, guild: self.guild, module: MODULE }
    }
    fn ready(&self, user: &str, now: i64) -> Result<String, String> {
        let Some(ch) = self.settings.text(self.guild, MODULE, "channel") else {
            return Err(
                "Confessions aren't set up here yet. An admin picks the confessions channel on the dashboard.".into()
            );
        };
        if self.data().get(&format!("block:{user}")).is_some() {
            return Err("You can't post confessions in this server.".into());
        }
        let wait = self.settings.int(self.guild, MODULE, "cooldownMinutes") * 60_000;
        let last = self.data().get(&format!("cd:{user}")).and_then(|v| v.as_i64()).unwrap_or(0);
        if wait > 0 && now - last < wait {
            return Err(format!("You can post again <t:{}:R>.", (last + wait) / 1000));
        }
        Ok(ch)
    }
    pub fn command(&self, ev: &CommandEvent) -> Vec<Action> {
        if let Err(no) = self.ready(&ev.member.id, ev.at_ms) {
            return private(no);
        }
        match ev.args.get("text").map(|t| t.trim()).filter(|t| !t.is_empty()) {
            Some(t) => self.submit(&ev.member.id, t, None, ev.at_ms),
            None => vec![form("conf:new", "Anonymous confession", "Your confession")],
        }
    }
    /// A confession or a reply (`reply_to`) from the form or the command.
    fn submit(&self, user: &str, text: &str, reply_to: Option<i64>, now: i64) -> Vec<Action> {
        let channel = match self.ready(user, now) {
            Ok(c) => c,
            Err(no) => return private(no),
        };
        let text = text.trim();
        if text.is_empty() {
            return private("Write something first.");
        }
        let d = self.data();
        let n = d.add("n", 1);
        d.set(&format!("cd:{user}"), &json!(now));
        let staff = self.settings.text(self.guild, MODULE, "staffChannel");
        let review = staff.is_some() && self.settings.bool(self.guild, MODULE, "approveFirst");
        d.set(&format!("c:{n}"), &json!({ "text": text, "by": user, "at": now, "replyTo": reply_to, "state": if review { "waiting" } else { "posted" } }));
        let mut out = Vec::new();
        if let Some(staff) = &staff {
            let mut log = Card::new(Area::General)
                .title(format!(
                    "{} #{n}{}",
                    if review { "⏳ Waiting:" } else { "🤫 Posted:" },
                    reply_to.map(|t| format!(" (reply to #{t})")).unwrap_or_default()
                ))
                .line(short(text, 1500))
                .line(format!("-# Sent by <@{user}> (only staff see this)"));
            if review {
                log = log.button(format!("conf:ok:{n}"), "Approve", ButtonStyle::Good).button(
                    format!("conf:no:{n}"),
                    "Deny",
                    ButtonStyle::Danger,
                );
            }
            log = log.button(format!("conf:block:{n}"), "Block sender", ButtonStyle::Plain);
            out.push(Action::Send { channel: staff.clone(), card: log, ping: Vec::new(), roles: Vec::new() });
        }
        if review {
            out.insert(0, private("📨 Sent! Staff check confessions before they're posted.").remove(0));
        } else {
            let note = if staff.is_some() { " Staff can see who sent it." } else { "" };
            out.insert(0, private(format!("🤫 Posted anonymously as #{n}.{note}")).remove(0));
            out.push(Action::Send {
                channel,
                card: public_card(n, text, reply_to),
                ping: Vec::new(),
                roles: Vec::new(),
            });
        }
        out
    }
    pub fn press(&self, ev: &ButtonEvent) -> Vec<Action> {
        let p: Vec<&str> = ev.id.split(':').collect();
        match p.as_slice() {
            ["conf", "new"] => match self.ready(&ev.member.id, ev.at_ms) {
                Ok(_) => vec![form("conf:new", "Anonymous confession", "Your confession")],
                Err(no) => private(no),
            },
            ["conf", "reply", n] => match self.ready(&ev.member.id, ev.at_ms) {
                Ok(_) => {
                    vec![form(&format!("conf:reply:{n}"), &format!("Reply to confession #{n}"), "Your anonymous reply")]
                }
                Err(no) => private(no),
            },
            ["conf", act @ ("ok" | "no" | "block"), n] => {
                if !perms::allowed(self.db, self.guild, &ev.member, MANAGE) {
                    return private("Only staff can do that (`confessions.manage`).");
                }
                let key = format!("c:{n}");
                let Some(mut c) = self.data().get(&key) else { return private("That confession is gone.") };
                let by = c["by"].as_str().unwrap_or("").to_string();
                if *act == "block" {
                    // the same button unblocks
                    let k = format!("block:{by}");
                    if self.data().get(&k).is_some() {
                        self.data().delete(&k);
                        return private(format!("Unblocked the sender of #{n}. They can post confessions again."));
                    }
                    self.data().set(&k, &json!({ "by": ev.member.id, "at": ev.at_ms }));
                    return private(format!(
                        "Blocked the sender of #{n} from confessions. Press the button again to unblock."
                    ));
                }
                if c["state"] != "waiting" {
                    return private("Someone already handled that one.");
                }
                let approved = *act == "ok";
                c["state"] = json!(if approved { "posted" } else { "denied" });
                self.data().set(&key, &c);
                let text = c["text"].as_str().unwrap_or("").to_string();
                let mut out = vec![Action::Update {
                    card: Card::new(Area::General)
                        .title(format!("{} #{n}", if approved { "✅ Approved" } else { "❌ Denied" }))
                        .line(short(&text, 1500))
                        .line(format!("-# Sent by <@{by}> · handled by <@{}>", ev.member.id)),
                }];
                if approved {
                    if let Some(ch) = self.settings.text(self.guild, MODULE, "channel") {
                        out.push(Action::Send {
                            channel: ch,
                            card: public_card(n.parse().unwrap_or(0), &text, c["replyTo"].as_i64()),
                            ping: Vec::new(),
                            roles: Vec::new(),
                        });
                    }
                }
                out
            }
            _ => private("That button is from an older message."),
        }
    }
    pub fn form(&self, ev: &FormEvent) -> Vec<Action> {
        let text = ev.values.get("text").cloned().unwrap_or_default();
        let reply_to = ev.id.strip_prefix("conf:reply:").and_then(|n| n.parse().ok());
        self.submit(&ev.member.id, &text, reply_to, ev.at_ms)
    }
}
