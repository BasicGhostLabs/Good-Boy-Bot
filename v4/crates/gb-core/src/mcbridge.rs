//! The Minecraft chat bridge: messages in a Discord channel show up in the game (through the server's RCON), and
//! the game's chat, joins, leaves and advancements show up in the channel (read from the server's log file, when
//! the bot runs on the same computer as the server, as with Basic Ghost Labs hosting).
//! The Discord layer talks to the server and reads the file; this keeps the rules and the wording.

use crate::integrations::{Fetch, MODULE};
use crate::{Action, Area, Card, MessageEvent, Settings};

/// The settings the bridge adds to Integrations.
pub const KEYS: [&str; 5] = ["mcChatChannel", "mcRcon", "mcRconPassword", "mcLogFile", "mcShowJoins"];

/// A Discord message in the bridge channel: said in the game as `[Discord] name: text`.
pub fn on_message(settings: &Settings, ev: &MessageEvent) -> Option<Action> {
    if ev.author.bot {
        return None;
    }
    let channel = settings.text(&ev.guild, MODULE, "mcChatChannel")?;
    if ev.place.channel != channel {
        return None;
    }
    let address = settings.text(&ev.guild, MODULE, "mcRcon")?;
    let password = settings.text(&ev.guild, MODULE, "mcRconPassword")?;
    let mut text: String = ev.text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !ev.files.is_empty() {
        text = format!(
            "{text} [{}]",
            if ev.files.len() == 1 { "1 file".to_string() } else { format!("{} files", ev.files.len()) }
        )
        .trim()
        .to_string();
    }
    if text.is_empty() {
        return None;
    }
    let name = if ev.author.name.is_empty() { "someone".to_string() } else { ev.author.name.clone() };
    Some(Action::Fetch(Box::new(Fetch::McSay { address, password, command: tellraw(&name, &text) })))
}

/// The game command that shows a Discord message to every player.
pub fn tellraw(name: &str, text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).take(240).collect();
    let name: String = name.chars().filter(|c| !c.is_control()).take(32).collect();
    let parts = serde_json::json!(["", { "text": "[Discord] ", "color": "blue" }, { "text": name, "color": "aqua" }, { "text": format!(": {text}"), "color": "white" }]);
    format!("tellraw @a {parts}")
}

/// One line of the server's log, as it should look in Discord (None for lines that are not chat or players).
/// Vanilla: `[12:34:56] [Server thread/INFO]: <Steve> hi`. Paper: `[12:34:56 INFO]: <Steve> hi`.
pub fn parse_line(line: &str, joins: bool) -> Option<String> {
    let (head, rest) = line.split_once("]: ")?;
    if !head.contains("INFO") {
        return None;
    }
    let rest = rest.trim_end().strip_prefix("[Not Secure] ").unwrap_or(rest.trim_end());
    if let Some(chat) = rest.strip_prefix('<') {
        let (who, said) = chat.split_once("> ")?;
        if !plausible_name(who) {
            return None;
        }
        return Some(format!("**{}**: {}", clean(who), clean(said)));
    }
    let who = rest.split(' ').next().unwrap_or("");
    if !plausible_name(who) {
        return None;
    }
    let tail = &rest[who.len()..];
    if joins && tail == " joined the game" {
        return Some(format!("🟢 **{}** joined", clean(who)));
    }
    if joins && tail == " left the game" {
        return Some(format!("🔴 **{}** left", clean(who)));
    }
    for kind in [" has made the advancement ", " has completed the challenge ", " has reached the goal "] {
        if let Some(what) = tail.strip_prefix(kind) {
            return Some(format!("🏆 **{}** got {}", clean(who), clean(what)));
        }
    }
    None
}
fn plausible_name(s: &str) -> bool {
    // Java names are 3 to 16 letters, digits and _ (Bedrock players through Geyser start with a dot or *)
    let s = s.trim_start_matches(['.', '*']);
    (1..=16).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
/// Game text can't ping anyone or break the Discord formatting.
fn clean(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().take(300) {
        if matches!(c, '*' | '_' | '~' | '`' | '|' | '>' | '\\') {
            out.push('\\');
        }
        out.push(c);
        if c == '@' {
            out.push('\u{200b}');
        }
    }
    out
}

/// The servers whose log the Discord layer should watch: (guild, log file, channel).
pub fn watched(settings: &Settings, guilds: &[String]) -> Vec<(String, String, String)> {
    guilds
        .iter()
        .filter_map(|g| {
            Some((g.clone(), settings.text(g, MODULE, "mcLogFile")?, settings.text(g, MODULE, "mcChatChannel")?))
        })
        .collect()
}
/// New lines from the log: one message for the lot, so a busy server doesn't post line by line.
pub fn from_game(settings: &Settings, guild: &str, lines: &[String]) -> Vec<Action> {
    let Some(channel) = settings.text(guild, MODULE, "mcChatChannel") else { return Vec::new() };
    let joins = settings.bool(guild, MODULE, "mcShowJoins");
    let said: Vec<String> = lines.iter().filter_map(|l| parse_line(l, joins)).collect();
    let mut out = Vec::new();
    let mut chunk = String::new();
    for line in said {
        if chunk.len() + line.len() > 1800 {
            out.push(std::mem::take(&mut chunk));
        }
        if !chunk.is_empty() {
            chunk.push('\n');
        }
        chunk.push_str(&line);
    }
    if !chunk.is_empty() {
        out.push(chunk);
    }
    out.into_iter()
        .take(5)
        .map(|text| Action::Send {
            channel: channel.clone(),
            card: Card::new(Area::General).line(text),
            ping: Vec::new(),
            roles: Vec::new(),
        })
        .collect()
}
