//! The connection to Discord. It does three small jobs and nothing else:
//!   1. turns what Discord sends into the core's plain events,
//!   2. hands them to the core (`gb_core::Bot`),
//!   3. carries out the actions the core asks for.
//!
//! It remembers very little: where each channel sits (for threads and categories) and the names of members it
//! has seen (for the leaderboard). It never keeps whole member lists or old messages, which is what keeps the
//! bot light on big servers.

use gb_core::bot::{Named, Opt, Takes};
use gb_core::{Action, Bot, ButtonEvent, Card, CommandEvent, FormEvent, Member, MessageEvent, Place};
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use twilight_gateway::{Event, EventTypeFlags, Intents, Shard, ShardId, StreamExt as _};
use twilight_http::request::AuditLogReason as _;
use twilight_http::Client;
use twilight_model::application::command::Command;
use twilight_model::application::interaction::application_command::CommandOptionValue;
use twilight_model::application::interaction::{Interaction, InteractionData};
use twilight_model::channel::message::{AllowedMentions, Component, MessageFlags};
use twilight_model::channel::Channel;
use twilight_model::guild::PartialMember;
use twilight_model::http::interaction::InteractionResponse;
use twilight_model::id::marker::{ApplicationMarker, ChannelMarker, GuildMarker, RoleMarker, UserMarker};
use twilight_model::id::Id;
use twilight_model::user::User;

mod dsp;
mod feeds;
pub mod hub;
mod icons;
mod lookup;
pub mod speech;
mod stream;
mod voice;
pub use lookup::{find_ytdlp, search_songs};
mod links;
mod rcon;
mod servermove;

/// A card as Discord's own component types. This is also the check that the core's layout is one Discord's
/// library accepts.
/// Whether a card carries something the member should keep (an export, a transcript). A picture (a game's board, a
/// card) is not: a private message with only pictures is taken down like any other once nobody is using it.
/// A short private note that only says something small ("Added to the queue", "Nothing is playing"): it goes away
/// by itself after `BRIEF_SECONDS`. Anything with a title, buttons, a menu, a picture or a file, several lines, a
/// command or a link to follow stays for the usual time.
fn brief(card: &Card) -> bool {
    let text = card.lines.join("\n");
    card.private
        && card.title.is_none()
        && card.buttons.is_empty()
        && card.select.is_none()
        && card.files.is_empty()
        && card.images.is_empty()
        && card.picture.is_none()
        && card.art.is_none()
        && card.bar.is_none()
        && !text.trim().is_empty()
        && text.chars().count() <= 200
        && !text.contains('\n')
        && !text.contains('`')
        && !text.contains("http")
}
const BRIEF_SECONDS: i64 = 10;
fn keeps_files(card: &Card) -> bool {
    card.files.iter().any(|f| {
        !matches!(
            f.name.rsplit('.').next().map(str::to_ascii_lowercase).as_deref(),
            Some("png" | "gif" | "jpg" | "jpeg" | "webp")
        )
    })
}
/// A private game window gets a Close button, so a player can put it away without waiting.
fn with_close(card: &Card) -> Card {
    if !card.private || card.area != gb_core::Area::Games || card.lines.is_empty() {
        return card.clone();
    }
    let closed =
        card.clone().button_with("gbclose".to_string(), "Close", gb_core::ButtonStyle::Plain, Some("✖️".into()));
    if components(&closed).is_ok() {
        closed
    } else {
        card.clone()
    }
}
pub fn components(card: &Card) -> Result<Vec<Component>, String> {
    // the card's own help text names commands the way they are typed now (`/mod ban`)
    let mut named = card.clone();
    named.title = named.title.map(|t| gb_core::folds::rewrite(&t).into_owned());
    for l in named.lines.iter_mut() {
        if let std::borrow::Cow::Owned(r) = gb_core::folds::rewrite(l) {
            *l = r;
        }
    }
    let d = named.to_discord().map_err(|e| e.to_string())?;
    serde_json::from_value(d["components"].clone())
        .map_err(|e| format!("the card is not a layout Discord accepts: {e}"))
}
/// What a message's cards say, as plain text (one entry per card).
fn card_texts(list: &[Component]) -> Vec<String> {
    fn walk(c: &Component, out: &mut Vec<String>) {
        match c {
            Component::TextDisplay(t) => out.push(t.content.clone()),
            Component::Container(x) => {
                for y in &x.components {
                    walk(y, out)
                }
            }
            Component::Section(x) => {
                for y in &x.components {
                    walk(y, out)
                }
            }
            _ => {}
        }
    }
    list.iter()
        .map(|c| {
            let mut v = Vec::new();
            walk(c, &mut v);
            v.join("\n")
        })
        .filter(|t| !t.is_empty())
        .collect()
}
/// The card's files, as Discord attachments (the card's layout points to them by name).
fn files_of(card: &Card) -> Vec<twilight_model::http::attachment::Attachment> {
    card.files
        .iter()
        .enumerate()
        .map(|(k, f)| {
            twilight_model::http::attachment::Attachment::from_bytes(f.name.clone(), f.data.to_vec(), k as u64)
        })
        .collect()
}
fn flags(card: &Card) -> MessageFlags {
    if card.private {
        MessageFlags::IS_COMPONENTS_V2 | MessageFlags::EPHEMERAL
    } else {
        MessageFlags::IS_COMPONENTS_V2
    }
}
/// Every description in a command (its parts and boxes too) gets its translations, so members whose Discord is set
/// to another language read it in theirs.
fn add_translations(v: &mut serde_json::Value) {
    if let Some(d) = v.get("description").and_then(|d| d.as_str()).map(str::to_string) {
        let list: serde_json::Map<String, serde_json::Value> = gb_core::lang::command_text(&d)
            .into_iter()
            .map(|(locale, t)| (locale.to_string(), json!(t.chars().take(100).collect::<String>())))
            .collect();
        if !list.is_empty() {
            v["description_localizations"] = json!(list);
        }
    }
    if let Some(options) = v.get_mut("options").and_then(|o| o.as_array_mut()) {
        for o in options {
            add_translations(o);
        }
    }
}
/// Discord requires every slash-command and sub-command description to contain 1–100 characters.
fn discord_description(value: &str, fallback: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return fallback.chars().take(100).collect();
    }
    value.chars().take(100).collect()
}
fn option_json(o: &Opt) -> serde_json::Value {
    // Discord's option types: 3 = text, 4 = a whole number, 6 = a member picker, 7 = a channel picker, 8 = a role picker
    let mut v = json!({ "name": o.name, "description": discord_description(o.about, o.name), "required": o.required });
    match o.takes {
        Takes::Member => v["type"] = json!(6),
        Takes::Text => v["type"] = json!(3),
        Takes::Whole { min, max } => {
            v["type"] = json!(4);
            v["min_value"] = json!(min);
            v["max_value"] = json!(max);
        }
        Takes::Role => v["type"] = json!(8),
        Takes::Category => {
            v["type"] = json!(7);
            v["channel_types"] = json!([4]);
        }
        Takes::AnyChannel => v["type"] = json!(7),
        Takes::YesNo => v["type"] = json!(5),
        Takes::Picture | Takes::Upload => v["type"] = json!(11),
        Takes::Channel => {
            v["type"] = json!(7);
            v["channel_types"] = json!([0, 5]);
        } // text and announcement channels
        Takes::Choice(list) => {
            v["type"] = json!(3);
            v["choices"] =
                json!(list.iter().map(|(name, value)| json!({ "name": name, "value": value })).collect::<Vec<_>>());
        }
    }
    v
}
/// The slash commands to register, from the core's list. Grouped commands become sub-commands (type 1).
/// Good Boy 3's right-click commands on a member: Warn member (moderation), View wallet and Pay member (economy).
pub const USER_COMMANDS: &[&str] = &["View wallet", "Pay member", "Warn member", "Message stats"];
/// Good Boy 3's right-click commands on a message.
/// Quote Image always makes the color quote (the black and white one is gone).
pub const MESSAGE_COMMANDS: &[&str] = &["Translate", "Quote Image", "Report message", "Save message"];
pub fn commands() -> Vec<Command> {
    gb_core::folds::menu()
        .iter()
        .map(|c| {
            // Discord wants the boxes that must be filled in listed before the optional ones
            let ordered = |list: &[Opt]| list.iter().filter(|o| o.required).chain(list.iter().filter(|o| !o.required)).map(option_json).collect::<Vec<_>>();
            // boxes that must be filled in are asked in a popup when the command runs (as in Good Boy 3), so Discord only
            // gets a command's boxes when they are all optional (the core leaves the others out of its list): `/rank`
            // runs straight away and can name a member right there. Parts stay real sub-commands, so `/mod ban` and
            // `/server backup create` are found by typing `ban` or `backup` in Discord's command bar.
            let options: Vec<serde_json::Value> = if c.subs.is_empty() {
                ordered(c.options)
            } else {
                // a part named "group part" (such as "type add" or "backup create") goes inside its group (type 2), in the order listed
                let mut out: Vec<serde_json::Value> = Vec::new();
                for s in c.subs {
                    match s.name.split_once(' ') {
                        None => out.push(json!({ "type": 1, "name": s.name, "description": discord_description(s.about, &format!("Run {}", s.name)), "options": ordered(s.options) })),
                        Some((group, part)) => {
                            let leaf = json!({ "type": 1, "name": part, "description": discord_description(s.about, &format!("Run {}", part)), "options": ordered(s.options) });
                            match out.iter_mut().find(|o| o["type"] == 2 && o["name"] == group) {
                                Some(g) => g["options"].as_array_mut().unwrap().push(leaf),
                                None => out.push(json!({ "type": 2, "name": group, "description": discord_description(gb_core::folds::part_group_about(c.name, group), "More options"), "options": [leaf] })),
                            }
                        }
                    }
                }
                out
            };
            // contexts [0] = servers only
            let mut v = json!({ "name": c.name, "description": discord_description(c.about, &format!("Run /{}", c.name)), "type": 1, "options": options, "contexts": [0], "version": "1" });
            add_translations(&mut v);
            serde_json::from_value(v).expect("a command Discord's library accepts")
        })
        // right-click > Apps > Warn member (Good Boy 3's user command): opens the warning form for that member
        // right-click > Apps: Good Boy 3's user commands
        .chain(USER_COMMANDS.iter().map(|name| serde_json::from_value(json!({ "name": name, "description": "", "type": 2, "contexts": [0], "version": "1" })).expect("a user command Discord's library accepts")))
        .chain(MESSAGE_COMMANDS.iter().map(|name| serde_json::from_value(json!({ "name": name, "description": "", "type": 3, "contexts": [0], "version": "1" })).expect("a message command Discord's library accepts")))
        .collect()
}

/// A member Discord sent along with a command (picked in a box, or right-clicked).
fn resolved_member(
    r: Option<&twilight_model::application::interaction::InteractionDataResolved>,
    id: twilight_model::id::Id<twilight_model::id::marker::UserMarker>,
) -> Option<Member> {
    let r = r?;
    let user = r.users.get(&id)?;
    let m = r.members.get(&id);
    let name = m.and_then(|m| m.nick.clone()).or_else(|| user.global_name.clone()).unwrap_or_else(|| user.name.clone());
    Some(Member {
        id: id.to_string(),
        name,
        avatar: user.avatar.map(|h| format!("https://cdn.discordapp.com/avatars/{id}/{h}.png?size=128")),
        roles: m.map(|m| m.roles.iter().map(|r| r.to_string()).collect()).unwrap_or_default(),
        bot: user.bot,
        perms: m.map(|m| m.permissions.bits()).unwrap_or(0),
        joined_at: m.and_then(|m| m.joined_at).map(|t| t.as_micros() / 1000),
    })
}

/// Where channels sit: each channel's parent (a thread's channel, or a channel's category) and whether it is a thread.
#[derive(Default)]
struct Places(HashMap<u64, (Option<u64>, bool)>);
impl Places {
    fn learn(&mut self, c: &Channel) {
        self.0.insert(c.id.get(), (c.parent_id.map(Id::get), c.kind.is_thread()));
    }
    fn forget(&mut self, id: Id<ChannelMarker>) {
        self.0.remove(&id.get());
    }
    fn place(&self, channel: Id<ChannelMarker>) -> Place {
        let id = channel.get();
        match self.0.get(&id) {
            Some((Some(parent), true)) => Place {
                channel: id.to_string(),
                thread_of: Some(parent.to_string()),
                category: self.0.get(parent).and_then(|(cat, _)| *cat).map(|c| c.to_string()),
            },
            Some((category, _)) => {
                Place { channel: id.to_string(), thread_of: None, category: category.map(|c| c.to_string()) }
            }
            None => Place::channel(&id.to_string()),
        }
    }
}
/// Names of members seen lately, for the leaderboard. Capped, so it cannot grow without end on a big server.
#[derive(Default)]
struct Names(HashMap<(u64, u64), String>);
impl Names {
    const MOST: usize = 20_000;
    fn learn(&mut self, guild: u64, user: u64, name: &str) {
        if self.0.len() >= Self::MOST && !self.0.contains_key(&(guild, user)) {
            self.0.clear(); // rare, and names come back as people talk
        }
        self.0.insert((guild, user), name.to_string());
    }
}

fn member_from(user: &User, member: Option<&PartialMember>, guild: Id<GuildMarker>) -> Member {
    let name =
        member.and_then(|m| m.nick.clone()).or_else(|| user.global_name.clone()).unwrap_or_else(|| user.name.clone());
    // a server avatar when they have one, else their own; none means Discord's default picture
    let avatar = match (member.and_then(|m| m.avatar), user.avatar) {
        (Some(hash), _) => {
            Some(format!("https://cdn.discordapp.com/guilds/{guild}/users/{}/avatars/{hash}.png?size=128", user.id))
        }
        (None, Some(hash)) => Some(format!("https://cdn.discordapp.com/avatars/{}/{hash}.png?size=128", user.id)),
        (None, None) => None,
    };
    Member {
        id: user.id.to_string(),
        name,
        avatar,
        roles: member.map(|m| m.roles.iter().map(|r| r.to_string()).collect()).unwrap_or_default(),
        bot: user.bot,
        perms: member.and_then(|m| m.permissions).map(|p| p.bits()).unwrap_or(0),
        joined_at: member.and_then(|m| m.joined_at).map(|t| t.as_micros() / 1000),
    }
}

/// A DM waiting for its server: (member, text, files, DM channel, message id, when).
type PendingDm = (Member, String, Vec<(String, String, u64)>, String, String, i64);
/// GIFs offered for a roleplay action: (server, action, from, to, the GIFs).
type RpPick = (String, String, String, Option<String>, Vec<String>);
/// A popup waiting for its "Continue" button: (who may open it, its id, its title, its boxes, when it was made).
type NextForm = (String, String, String, Vec<gb_core::Field>, i64);
/// A private message that goes when nobody has touched it for a while.
struct Dismiss {
    token: String,
    followup: Option<Id<twilight_model::id::marker::MessageMarker>>,
    due: i64,
}
struct Link {
    bot: Arc<Bot>,
    http: Client,
    app: Id<ApplicationMarker>,
    /// The bot's own user id (it gives itself access to the private channels it makes).
    me: Id<UserMarker>,
    places: Mutex<Places>,
    names: Mutex<Names>,
    /// Music in voice.
    voice: Arc<voice::Voice>,
    /// The helper music bots' sound, by number (index 0 is unused: the main bot's is `voice`).
    helper_voices: Vec<Option<Arc<voice::Voice>>>,
    /// For fetching pictures (avatars and backgrounds on rank cards) and keeping files.
    web: reqwest::Client,
    /// The bot's data folder (ticket files are kept under it).
    data: std::path::PathBuf,
    /// Purges running, by channel: set to stop one.
    purges: Mutex<HashMap<String, Arc<std::sync::atomic::AtomicBool>>>,
    /// What each member was last seen playing ("server:user"), so a change can be told apart (game roles).
    playing: Mutex<HashMap<String, Vec<String>>>,
    /// Each member's roles as last seen ("server:user"): Discord doesn't say them when someone leaves, and Good Boy
    /// 3 gives them back if the member returns.
    member_roles: Mutex<HashMap<String, Vec<String>>>,
    /// GIFs shown to pick from for a roleplay action: pick id → (server, action, from, to, the GIFs).
    rp_picks: Mutex<HashMap<String, RpPick>>,
    /// A popup that was due to open straight after another popup (Discord cannot do that): kept for the "Continue" button.
    next_forms: Mutex<HashMap<String, NextForm>>,
    /// Interactions that were slow and so were acknowledged early; their answer goes out as an edit or a follow-up.
    slow: Mutex<std::collections::HashSet<u64>>,
    /// Each server's invites as last seen: code → (uses, who made it, most uses), to tell which one a new member used.
    invites: Mutex<HashMap<u64, HashMap<String, gb_core::invites::Invite>>>,
    /// A member's DM waiting for them to pick which server's staff it is for.
    mm_pending: Mutex<HashMap<u64, PendingDm>>,
    /// Private messages waiting to be taken down: key → (the interaction token that can delete it, the follow-up it is
    /// (none for the first answer), when it goes).
    dismiss: Mutex<HashMap<String, Dismiss>>,
}
impl Link {
    /// Carries out one action. Err says, in plain words, why Discord would not do it.
    /// The webhook this bot uses to speak as someone else in a channel (made the first time, then remembered).
    /// A proxied message that could not be sent says why in the channel, once in five minutes per channel (the reason
    /// otherwise only reaches the Logs page, and the member just sees nothing happen).
    async fn proxy_notice(&self, channel: Id<ChannelMarker>, why: &str) {
        static LAST: std::sync::OnceLock<Mutex<HashMap<u64, i64>>> = std::sync::OnceLock::new();
        let now = now_ms();
        {
            let mut last = LAST.get_or_init(Mutex::default).lock().unwrap_or_else(|p| p.into_inner());
            if now - last.get(&channel.get()).copied().unwrap_or(0) < 5 * 60_000 {
                return;
            }
            last.insert(channel.get(), now);
        }
        let _ = self.http.create_message(channel).content(&format!("🧩 Plural proxy: {why}")).await;
    }
    async fn proxy_webhook(
        &self,
        channel: Id<ChannelMarker>,
    ) -> Result<(Id<twilight_model::id::marker::WebhookMarker>, String), String> {
        type Hook = (Id<twilight_model::id::marker::WebhookMarker>, String);
        static CACHE: std::sync::OnceLock<Mutex<HashMap<u64, Hook>>> = std::sync::OnceLock::new();
        let cache = CACHE.get_or_init(Mutex::default);
        if let Some(found) = cache.lock().unwrap_or_else(|p| p.into_inner()).get(&channel.get()).cloned() {
            return Ok(found);
        }
        const NO: &str = "I can't make a webhook here. Give my role **Manage Webhooks** in this channel.";
        let existing = self
            .http
            .channel_webhooks(channel)
            .await
            .map_err(|_| NO.to_string())?
            .models()
            .await
            .map_err(|e| e.to_string())?;
        let mine = existing.into_iter().find(|w| w.name.as_deref() == Some("Good Boy proxy") && w.token.is_some());
        let hook = match mine {
            Some(w) => w,
            None => self
                .http
                .create_webhook(channel, "Good Boy proxy")
                .await
                .map_err(|_| NO.to_string())?
                .model()
                .await
                .map_err(|e| e.to_string())?,
        };
        let token = hook.token.clone().ok_or_else(|| NO.to_string())?;
        cache.lock().unwrap_or_else(|p| p.into_inner()).insert(channel.get(), (hook.id, token.clone()));
        Ok((hook.id, token))
    }
    async fn perform(&self, guild: Id<GuildMarker>, mut action: Action) -> Result<(), String> {
        // posts nobody asked for in words (a welcome, a reminder) are in the server's language
        gb_core::lang::localize(&self.bot.settings, &guild.to_string(), None, std::slice::from_mut(&mut action));
        gb_core::card::dress(&self.bot.settings, &guild.to_string(), std::slice::from_mut(&mut action));
        self.draw_banners(std::slice::from_mut(&mut action), 6000).await;
        // pictures kept on Discord (an uploaded avatar) come with a link that runs out: a fresh one is asked for first
        if let Some(card) = card_of(&mut action) {
            if let Some(p) = card.picture.take() {
                card.picture = Some(self.fresh_link(&p).await);
            }
            for i in 0..card.images.len() {
                let fresh = self.fresh_link(&card.images[i]).await;
                card.images[i] = fresh;
            }
        }
        if let Action::Send { card, .. } | Action::Post { card, .. } = &mut action {
            self.attach_uploads(card).await;
        }
        if let Action::Proxy { avatar: Some(a), .. } = &mut action {
            *a = self.fresh_link(a).await;
        }
        const NO: &str = "Discord refused. My role may be below theirs, or I'm missing the permission for that.";
        let user_id = |u: &str| u.parse::<Id<UserMarker>>().map_err(|_| "That is not a member.".to_string());
        match action {
            Action::Send { channel, card, ping, roles } => {
                let Ok(channel) = channel.parse::<Id<ChannelMarker>>() else { return Ok(()) };
                // a card with a rank picture (a level-up shown as the member's own card): the picture goes up with the card's
                // buttons and a line of text, and nobody is pinged unless the action says so. If it cannot be drawn, the text card goes instead.
                // a welcome or goodbye card: the picture goes up with the message's words; the text card goes if it cannot be drawn
                if let Some(gb_core::Art::Greeting(art)) = &card.art {
                    let mentions = AllowedMentions {
                        parse: Vec::new(),
                        replied_user: false,
                        roles: Vec::new(),
                        users: ping.iter().filter_map(|u| u.parse::<Id<UserMarker>>().ok()).collect(),
                    };
                    if let Some(bytes) = self.draw_greeting(art).await {
                        let said = card.lines.join("\n");
                        let file =
                            twilight_model::http::attachment::Attachment::from_bytes("greeting.png".into(), bytes, 0);
                        self.http
                            .create_message(channel)
                            .content(&said)
                            .attachments(&[file])
                            .allowed_mentions(Some(&mentions))
                            .await
                            .map_err(|e| post_refusal(channel, &e))?;
                        return Ok(());
                    }
                    let mut text = card.clone();
                    text.art = None;
                    let parts = components(&text)?;
                    self.http
                        .create_message(channel)
                        .flags(flags(&text))
                        .components(&parts)
                        .allowed_mentions(Some(&mentions))
                        .await
                        .map_err(|e| post_refusal(channel, &e))?;
                    return Ok(());
                }
                if let Some(gb_core::Art::Rank(art)) = &card.art {
                    if let Some((name, bytes)) = self.draw_rank(&guild.to_string(), art).await {
                        let buttons: Vec<serde_json::Value> = card
                            .buttons
                            .iter()
                            .map(|b| {
                                let mut x = json!({ "type": 2, "style": 2, "custom_id": b.id, "label": b.label });
                                if let Some(e) = &b.emoji {
                                    x["emoji"] = json!({ "name": e });
                                }
                                x
                            })
                            .collect();
                        let rows =
                            if buttons.is_empty() { json!([]) } else { json!([{ "type": 1, "components": buttons }]) };
                        let parts = serde_json::from_value::<Vec<Component>>(rows).unwrap_or_default();
                        let mentions = AllowedMentions {
                            parse: Vec::new(),
                            replied_user: false,
                            roles: Vec::new(),
                            users: ping.iter().filter_map(|u| u.parse::<Id<UserMarker>>().ok()).collect(),
                        };
                        let file = twilight_model::http::attachment::Attachment::from_bytes(name.into(), bytes, 0);
                        let said = card.title.clone().unwrap_or_default();
                        self.http
                            .create_message(channel)
                            .content(&said)
                            .components(&parts)
                            .attachments(&[file])
                            .allowed_mentions(Some(&mentions))
                            .await
                            .map_err(|e| post_refusal(channel, &e))?;
                        return Ok(());
                    }
                    let mut text = card.clone();
                    text.art = None;
                    let parts = components(&text)?;
                    let mentions = AllowedMentions {
                        parse: Vec::new(),
                        replied_user: false,
                        roles: Vec::new(),
                        users: ping.iter().filter_map(|u| u.parse::<Id<UserMarker>>().ok()).collect(),
                    };
                    self.http
                        .create_message(channel)
                        .flags(flags(&text))
                        .components(&parts)
                        .allowed_mentions(Some(&mentions))
                        .await
                        .map_err(|e| post_refusal(channel, &e))?;
                    return Ok(());
                }
                let parts = components(&card)?;
                // only the people and roles the card names may be pinged; never everyone
                let mentions = AllowedMentions {
                    parse: Vec::new(),
                    replied_user: false,
                    roles: roles.iter().filter_map(|r| r.parse::<Id<RoleMarker>>().ok()).collect(),
                    users: ping.iter().filter_map(|u| u.parse::<Id<UserMarker>>().ok()).collect(),
                };
                self.http
                    .create_message(channel)
                    .flags(flags(&card))
                    .components(&parts)
                    .attachments(&files_of(&card))
                    .allowed_mentions(Some(&mentions))
                    .await
                    .map_err(|e| post_refusal(channel, &e))?;
            }
            Action::Post { channel, card, note, ping, roles } => {
                let Ok(channel) = channel.parse::<Id<ChannelMarker>>() else { return Ok(()) };
                let parts = components(&card)?;
                let mentions = AllowedMentions {
                    parse: Vec::new(),
                    replied_user: false,
                    roles: roles.iter().filter_map(|r| r.parse::<Id<RoleMarker>>().ok()).collect(),
                    users: ping.iter().filter_map(|u| u.parse::<Id<UserMarker>>().ok()).collect(),
                };
                let sent = self
                    .http
                    .create_message(channel)
                    .flags(flags(&card))
                    .components(&parts)
                    .attachments(&files_of(&card))
                    .allowed_mentions(Some(&mentions))
                    .await
                    .map_err(|e| post_refusal(channel, &e))?
                    .model()
                    .await
                    .map_err(|e| e.to_string())?;
                // a note ending in ";pin": the message is pinned in the channel once it is up (panels from the dashboard)
                let (note, pin) = match note.strip_suffix(";pin") {
                    Some(n) => (n.to_string(), true),
                    None => (note, false),
                };
                self.bot.on_posted(&guild.to_string(), &note, &sent.id.to_string());
                if pin {
                    self.http.create_pin(channel, sent.id).await.map_err(|_| format!("The panel is posted, but I couldn't pin it in <#{channel}>. Give my role **Pin Messages** (or Manage Messages) there."))?;
                }
            }
            Action::Access { channel, user, see, write } => {
                use twilight_model::guild::Permissions as P;
                use twilight_model::http::permission_overwrite::{PermissionOverwrite, PermissionOverwriteType};
                let (Ok(c), Ok(u)) = (channel.parse::<Id<ChannelMarker>>(), user.parse::<Id<UserMarker>>()) else {
                    return Ok(());
                };
                if !see {
                    self.http.delete_channel_permission(c).member(u).await.map_err(|_| {
                        "Discord would not change who can see the channel. I need Manage Channels there.".to_string()
                    })?;
                } else {
                    let read = P::VIEW_CHANNEL | P::READ_MESSAGE_HISTORY;
                    let talk = P::SEND_MESSAGES | P::ATTACH_FILES | P::EMBED_LINKS;
                    let over = PermissionOverwrite {
                        allow: Some(if write { read | talk } else { read }),
                        deny: Some(if write { P::empty() } else { P::SEND_MESSAGES }),
                        id: u.cast(),
                        kind: PermissionOverwriteType::Member,
                    };
                    self.http.update_channel_permission(c, &over).await.map_err(|_| {
                        "Discord would not change who can write in the channel. I need Manage Channels there."
                            .to_string()
                    })?;
                }
            }
            Action::RenameChannel { channel, name } => {
                if let Ok(c) = channel.parse::<Id<ChannelMarker>>() {
                    self.http
                        .update_channel(c)
                        .name(&name)
                        .await
                        .map_err(|e| format!("Could not rename channel {c}: {e}"))?;
                }
            }
            Action::DeleteChannel { channel, after_secs } => {
                if let Ok(c) = channel.parse::<Id<ChannelMarker>>() {
                    tokio::time::sleep(std::time::Duration::from_secs(after_secs.min(60) as u64)).await;
                    self.http.delete_channel(c).await.map_err(|e| format!("Could not delete channel {c}: {e}"))?;
                }
            }
            Action::MoveChannel { channel, category } => {
                if let (Ok(c), Ok(cat)) = (channel.parse::<Id<ChannelMarker>>(), category.parse::<Id<ChannelMarker>>())
                {
                    self.http
                        .update_channel(c)
                        .parent_id(Some(cat))
                        .reason("Ticket setup: move tickets into the ticket category")
                        .await
                        .map_err(|e| format!("Could not move channel {c}: {e}"))?;
                }
            }
            Action::Transcript { channel, head, to } => {
                let file = self.transcript(&channel, &head).await;
                for t in to {
                    self.deliver_transcript(&t, file.as_ref(), None).await;
                }
            }
            Action::KeepFiles { dir, files, post } => self.keep_files(&dir, &files, post).await,
            Action::HostPicture { user, url, label, note } => {
                let kept = if note.starts_with("plsong:") {
                    self.host_song(guild, &user, &url, &label).await
                } else {
                    self.host_picture(guild, &user, &url, &label).await
                };
                if let Ok(lasting) = &kept {
                    if *lasting != url {
                        self.remember_picture(&url, lasting);
                    }
                }
                for a in self.bot.on_picture(&guild.to_string(), &note, kept, now_ms()) {
                    Box::pin(self.perform(guild, a)).await.unwrap_or_else(|e| eprintln!("{e}"));
                }
            }
            // these two only make sense as the answer to a button or a form (see `on_interaction`)
            Action::Form { .. } | Action::OpenChannel { .. } => {}
            Action::Edit { channel, message, mut card } => {
                if let (Ok(c), Ok(m)) = (channel.parse::<Id<ChannelMarker>>(), message.parse()) {
                    // a picture uploaded with the change goes up with the message as its own file
                    self.attach_uploads(&mut card).await;
                    let parts = components(&card)?;
                    let files = files_of(&card);
                    let mut req = self.http.update_message(c, m).components(Some(&parts));
                    if !files.is_empty() {
                        req = req.attachments(&files);
                    }
                    req.await.map_err(|e| format!("Could not update a message in channel {c}: {e}"))?;
                }
            }
            Action::Snapshot { by } => {
                let g = guild.to_string();
                let backup = match self.layout(guild).await {
                    Ok(layout) => {
                        let _ = self.bot.backup_saved(&g, &format!("lockdown by {by}"), &layout, now_ms());
                        self.bot.db.get().backups(&g).ok().and_then(|l| l.first().map(|b| b.0))
                    }
                    Err(_) => None,
                };
                let filled = self.read_history(guild).await;
                for a in self.bot.on_snapshot(&g, backup, filled) {
                    Box::pin(self.perform(guild, a)).await?;
                }
            }
            Action::Repost { channel, by } => {
                let Ok(c) = channel.parse::<Id<ChannelMarker>>() else { return Ok(()) };
                let (done, why) = self.repost_saved(guild, c).await;
                eprintln!(
                    "Put back {done} saved messages in {c} for {by}{}",
                    why.map(|w| format!(" ({w})")).unwrap_or_default()
                );
            }
            Action::Lockdown { on, scope, clear_voice, .. } => {
                let locked = self.lockdown(guild, on, &scope).await;
                // out of voice as the lock starts (Discord: a member's channel set to none)
                for u in clear_voice.iter().filter_map(|u| u.parse::<Id<twilight_model::id::marker::UserMarker>>().ok())
                {
                    let _ = self.http.update_guild_member(guild, u).channel_id(None).reason("Lockdown").await;
                }
                locked?
            }
            Action::BiteWatch { .. } => {} // handled with the answer to the press (see `on_interaction`)
            Action::EditOrPost { channel, message, card, note } => {
                let edited = match (
                    channel.parse::<Id<ChannelMarker>>(),
                    message.parse::<Id<twilight_model::id::marker::MessageMarker>>(),
                ) {
                    (Ok(c), Ok(m)) => match components(&card) {
                        Ok(parts) => self.http.update_message(c, m).components(Some(&parts)).await.is_ok(),
                        Err(_) => false,
                    },
                    _ => false,
                };
                // the message is gone (or can't be changed): put the card up again
                if !edited {
                    Box::pin(
                        self.perform(guild, Action::Post { channel, card, note, ping: Vec::new(), roles: Vec::new() }),
                    )
                    .await?;
                }
            }
            Action::CreateRole { name, color, hoist, below, give_to, note, mentionable } => {
                let mut req = self
                    .http
                    .create_role(guild)
                    .name(&name)
                    .hoist(hoist)
                    .mentionable(mentionable)
                    .permissions(twilight_model::guild::Permissions::empty());
                if let Some(c) = color {
                    req = req.color(c);
                }
                let role = match req.await {
                    Ok(r) => r.model().await.map_err(|e| e.to_string())?,
                    Err(e) => {
                        return Err(format!(
                            "Could not make the role {name} (the bot needs Manage Roles, high in the list): {e}"
                        ))
                    }
                };
                // just below the anchor role, never above the bot's own highest role (Good Boy 3's placing)
                let g = guild.to_string();
                let dir = &self.bot.directory;
                if let Some(top) = dir.my_top(&g) {
                    let anchor = below.as_deref().and_then(|a| dir.role(&g, a)).map(|r| r.position).unwrap_or(top);
                    let target = (anchor - 1).min(top - 1).max(1) as u64;
                    let _ = self
                        .http
                        .update_role_positions(
                            guild,
                            &[twilight_model::guild::RolePosition { id: role.id, position: target }],
                        )
                        .await;
                }
                if let Ok(user) =
                    user_id(&give_to).map_err(|_| ()).and_then(|u| if give_to.is_empty() { Err(()) } else { Ok(u) })
                {
                    if let Err(e) = self.http.add_guild_member_role(guild, user, role.id).reason("Profile role").await {
                        eprintln!(
                            "Made the role {} but could not give it (move the bot's role higher): {e}",
                            role.name
                        );
                    }
                }
                for action in self.bot.on_role_made(&g, &note, &role.id.to_string(), now_ms()) {
                    Box::pin(self.perform(guild, action)).await.unwrap_or_else(|e| eprintln!("{e}"));
                }
            }
            Action::EditRole { role, name, color } => {
                if let Ok(r) = role.parse::<Id<RoleMarker>>() {
                    let mut req = self.http.update_role(guild, r).reason("Profile edit");
                    if let Some(n) = name.as_deref() {
                        req = req.name(Some(n));
                    }
                    if let Some(c) = color {
                        req = req.color(Some(c));
                    }
                    req.await.map_err(|e| format!("Could not change role {r}: {e}"))?;
                }
            }
            Action::Nick { user, nick, reason } => {
                let u = user.parse::<Id<UserMarker>>().map_err(|_| "That member is gone.".to_string())?;
                self.http.update_guild_member(guild, u).nick(nick.as_deref()).reason(&reason).await.map_err(|e| {
                    format!("Could not change the nickname (the bot needs Manage Nicknames and a higher role): {e}")
                })?;
            }
            Action::RolePerms { role, perms, reason } => {
                let r = role.parse::<Id<RoleMarker>>().map_err(|_| "That role is gone.".to_string())?;
                self.http
                    .update_role(guild, r)
                    .permissions(twilight_model::guild::Permissions::from_bits_truncate(perms))
                    .reason(&reason)
                    .await
                    .map_err(|e| format!("Could not change the role's permissions (the bot needs Manage Roles and a higher role): {e}"))?;
            }
            Action::GuildSafety { verification, content_filter, reason } => {
                let mut req = self.http.update_guild(guild).reason(&reason);
                if let Some(v) = verification {
                    req = req.verification_level(Some(twilight_model::guild::VerificationLevel::from(v)));
                }
                if let Some(c) = content_filter {
                    req = req.explicit_content_filter(Some(twilight_model::guild::ExplicitContentFilter::from(c)));
                }
                req.await.map_err(|e| {
                    format!("Could not change the server's safety settings (the bot needs Manage Server): {e}")
                })?;
            }
            Action::PauseInvites { hours, reason } => {
                // Discord's "pause invites" and "pause DMs" switch, at most 24 hours ahead
                let until = if hours == 0 {
                    serde_json::Value::Null
                } else {
                    let at = now_ms() + i64::from(hours.min(24)) * 3_600_000 - 60_000;
                    match twilight_model::util::Timestamp::from_micros(at * 1000) {
                        Ok(t) => serde_json::Value::String(t.iso_8601().to_string()),
                        Err(_) => return Err("Could not work out the time to pause invites until.".into()),
                    }
                };
                let token = self.http.token().unwrap_or_default().to_string();
                let res = self
                    .web
                    .put(format!("https://discord.com/api/v10/guilds/{guild}/incident-actions"))
                    .header("Authorization", token)
                    .header("X-Audit-Log-Reason", percent_reason(&reason))
                    .json(&serde_json::json!({ "invites_disabled_until": until, "dms_disabled_until": until }))
                    .send()
                    .await
                    .map_err(|e| format!("Could not reach Discord to pause invites: {e}"))?;
                if !res.status().is_success() {
                    return Err(format!(
                        "Discord would not pause invites ({}). The bot needs the Manage Server permission.",
                        res.status()
                    ));
                }
            }
            Action::DeleteRole { role, reason } => {
                if let Ok(r) = role.parse::<Id<RoleMarker>>() {
                    let _ = self.http.delete_role(guild, r).reason(&reason).await;
                }
            }
            Action::OpenThread { channel, name, card, roles, note } => {
                let c = channel.parse::<Id<ChannelMarker>>().map_err(|_| "That channel is gone.".to_string())?;
                let parts = components(&card)?;
                let ping = AllowedMentions {
                    roles: roles.iter().filter_map(|r| r.parse().ok()).collect(),
                    ..Default::default()
                };
                let kind = async { self.http.channel(c).await.ok()?.model().await.ok() }.await.map(|ch| ch.kind);
                let thread = if kind == Some(twilight_model::channel::ChannelType::GuildForum) {
                    let made = self
                        .http
                        .create_forum_thread(c, &name)
                        .message()
                        .flags(MessageFlags::IS_COMPONENTS_V2)
                        .components(&parts)
                        .allowed_mentions(Some(&ping))
                        .await
                        .map_err(|e| format!("I couldn't open a modmail thread in <#{c}>: {e}"))?;
                    made.model().await.map_err(|e| e.to_string())?.channel.id
                } else {
                    let starter = self
                        .http
                        .create_message(c)
                        .flags(MessageFlags::IS_COMPONENTS_V2)
                        .components(&parts)
                        .allowed_mentions(Some(&ping))
                        .await
                        .map_err(|e| format!("I couldn't post in <#{c}>: {e}"))?
                        .model()
                        .await
                        .map_err(|e| e.to_string())?;
                    self.http
                        .create_thread_from_message(c, starter.id, &name)
                        .auto_archive_duration(twilight_model::channel::thread::AutoArchiveDuration::Week)
                        .await
                        .map_err(|e| format!("I couldn't open a modmail thread: {e}"))?
                        .model()
                        .await
                        .map_err(|e| e.to_string())?
                        .id
                };
                self.places.lock().unwrap_or_else(|p| p.into_inner()).0.insert(thread.get(), (Some(c.get()), true));
                for action in self.bot.on_thread_made(&guild.to_string(), &note, &thread.to_string(), now_ms()) {
                    Box::pin(self.perform(guild, action)).await.unwrap_or_else(|e| eprintln!("{e}"));
                }
            }
            Action::Relay { user, card, channel, message } => {
                let (Ok(u), Ok(c), Ok(m)) = (
                    user_id(&user),
                    channel.parse::<Id<ChannelMarker>>(),
                    message.parse::<Id<twilight_model::id::marker::MessageMarker>>(),
                ) else {
                    return Ok(());
                };
                let parts = components(&card)?;
                let sent = async {
                    let dm = self.http.create_private_channel(u).await.ok()?.model().await.ok()?;
                    self.http.create_message(dm.id).flags(MessageFlags::IS_COMPONENTS_V2).components(&parts).await.ok()
                }
                .await
                .is_some();
                let emoji = twilight_http::request::channel::reaction::RequestReactionType::Unicode {
                    name: if sent { "📨" } else { "⚠️" },
                };
                let _ = self.http.create_reaction(c, m, &emoji).await;
                if !sent {
                    let _ = self
                        .http
                        .create_message(c)
                        .content("I couldn't DM them (they may have DMs from this server turned off).")
                        .reply(m)
                        .await;
                }
            }
            Action::ArchiveThread { thread } => {
                if let Ok(t) = thread.parse::<Id<ChannelMarker>>() {
                    let _ = self.http.update_thread(t).archived(true).await;
                }
            }
            Action::DmIfCanSee { user, channel, card } => {
                let (Ok(u), Ok(c)) = (user_id(&user), channel.parse::<Id<ChannelMarker>>()) else { return Ok(()) };
                if !can_see(self, guild, u, c).await {
                    return Ok(());
                }
                let parts = components(&card)?;
                if let Ok(dm) =
                    async { self.http.create_private_channel(u).await.ok()?.model().await.ok() }.await.ok_or(())
                {
                    let _ =
                        self.http.create_message(dm.id).flags(MessageFlags::IS_COMPONENTS_V2).components(&parts).await;
                }
            }
            Action::OpenRoom { name, category, inherit_from, limit, owner, allow, lock, move_in, note } => {
                use twilight_model::channel::permission_overwrite::{
                    PermissionOverwrite, PermissionOverwriteType as Kind,
                };
                use twilight_model::guild::Permissions as P;
                let room = P::VIEW_CHANNEL | P::CONNECT | P::SPEAK | P::STREAM | P::USE_VAD;
                let cat = category.as_deref().and_then(|c| c.parse::<Id<ChannelMarker>>().ok());
                // permissions come from the room's category (or the lobby when it has none), except the owner's and mine
                let inherit = inherit_from.parse::<Id<ChannelMarker>>().ok();
                let lobby = match inherit {
                    Some(c) => async { self.http.channel(c).await.ok()?.model().await.ok() }.await,
                    None => None,
                };
                let parent_id = cat.or_else(|| lobby.as_ref().and_then(|l| l.parent_id));
                let source = match parent_id {
                    Some(p) => async { self.http.channel(p).await.ok()?.model().await.ok() }.await,
                    None => lobby,
                };
                let mine = owner
                    .iter()
                    .chain(allow.iter())
                    .filter_map(|u| u.parse::<Id<UserMarker>>().ok())
                    .collect::<Vec<_>>();
                let mut over: Vec<PermissionOverwrite> = source
                    .and_then(|s| s.permission_overwrites)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|o| o.id.get() != self.me.get() && !mine.iter().any(|u| u.get() == o.id.get()))
                    .collect();
                if lock {
                    over.retain(|o| o.id.get() != guild.get());
                    over.push(PermissionOverwrite {
                        allow: P::empty(),
                        deny: P::CONNECT,
                        id: guild.cast(),
                        kind: Kind::Role,
                    });
                }
                over.extend(mine.iter().map(|u| PermissionOverwrite {
                    allow: room,
                    deny: P::empty(),
                    id: u.cast(),
                    kind: Kind::Member,
                }));
                over.push(PermissionOverwrite {
                    allow: room | P::MANAGE_CHANNELS | P::MOVE_MEMBERS,
                    deny: P::empty(),
                    id: self.me.cast(),
                    kind: Kind::Member,
                });
                let mut req = self
                    .http
                    .create_guild_channel(guild, &name)
                    .kind(twilight_model::channel::ChannelType::GuildVoice)
                    .user_limit(limit.min(99) as u16)
                    .permission_overwrites(&over);
                if let Some(p) = parent_id {
                    req = req.parent_id(p);
                }
                let made = match req.await { Ok(r) => r.model().await.map_err(|e| e.to_string())?, Err(_) => return Err("I couldn't create the room (I need Manage Channels and Move Members, and the category needs space).".into()) };
                for a in self.bot.on_room_made(&guild.to_string(), &note, &made.id.to_string()) {
                    Box::pin(self.perform(guild, a)).await?;
                }
                let mut moved_any = move_in.is_empty();
                for u in &move_in {
                    if let Ok(u) = u.parse::<Id<UserMarker>>() {
                        if self.http.update_guild_member(guild, u).channel_id(Some(made.id)).await.is_ok() {
                            moved_any = true;
                        }
                    }
                }
                if !moved_any {
                    for a in self.bot.on_room_unused(&guild.to_string(), &made.id.to_string()) {
                        Box::pin(self.perform(guild, a)).await?;
                    }
                }
            }
            Action::RoomEdit { channel, name, limit } => {
                let Ok(c) = channel.parse::<Id<ChannelMarker>>() else { return Ok(()) };
                let mut req = self.http.update_channel(c);
                if let Some(n) = &name {
                    req = req.name(n);
                }
                if let Some(l) = limit {
                    req = req.user_limit(l.min(99) as u16);
                }
                req.await
                    .map_err(|_| "Discord would not change that room. I need Manage Channels there.".to_string())?;
            }
            Action::Overwrite { channel, id, role, allow, deny, clear } => {
                use twilight_model::guild::Permissions as P;
                use twilight_model::http::permission_overwrite::{PermissionOverwrite, PermissionOverwriteType};
                let (Ok(c), Ok(target)) =
                    (channel.parse::<Id<ChannelMarker>>(), id.parse::<Id<twilight_model::id::marker::GenericMarker>>())
                else {
                    return Ok(());
                };
                // what is there now stays, except the bits being set or cleared (like editing in Discord)
                let old = async { self.http.channel(c).await.ok()?.model().await.ok() }
                    .await
                    .and_then(|ch| ch.permission_overwrites)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|o| o.id.get() == target.get());
                let touched = P::from_bits_truncate(allow | deny | clear);
                let (old_allow, old_deny) = old.map(|o| (o.allow, o.deny)).unwrap_or((P::empty(), P::empty()));
                let over = PermissionOverwrite {
                    allow: Some((old_allow & !touched) | P::from_bits_truncate(allow)),
                    deny: Some((old_deny & !touched) | P::from_bits_truncate(deny)),
                    id: target,
                    kind: if role { PermissionOverwriteType::Role } else { PermissionOverwriteType::Member },
                };
                self.http.update_channel_permission(c, &over).await.map_err(|_| {
                    "Discord would not change who can use that room. I need Manage Channels there.".to_string()
                })?;
            }
            Action::ClearOverwrite { channel, id } => {
                if let (Ok(c), Ok(u)) = (channel.parse::<Id<ChannelMarker>>(), id.parse::<Id<UserMarker>>()) {
                    let _ = self.http.delete_channel_permission(c).member(u).await;
                }
            }
            Action::Deafen { user, deaf } => {
                let Ok(u) = user.parse::<Id<UserMarker>>() else { return Ok(()) };
                self.http.update_guild_member(guild, u).deaf(deaf).await.map_err(|_| {
                    "I couldn't deafen that member (I need Deafen Members, and they must be in voice).".to_string()
                })?;
            }
            Action::MoveMember { user, channel } => {
                let Ok(u) = user.parse::<Id<UserMarker>>() else { return Ok(()) };
                let to = channel.and_then(|c| c.parse::<Id<ChannelMarker>>().ok());
                self.http.update_guild_member(guild, u).channel_id(to).await.map_err(|_| {
                    "I couldn't move that member (I need Move Members, and they must be in voice).".to_string()
                })?;
            }
            Action::Inactive(ask) => {
                let facts = self.member_facts(guild).await;
                for a in self.bot.inactive(&guild.to_string(), &ask, &facts, now_ms()) {
                    Box::pin(self.perform(guild, a)).await?;
                }
            }
            Action::KickInactive { user, reason, dm } => {
                let Ok(u) = user.parse::<Id<UserMarker>>() else { return Ok(()) };
                if let Some(text) = dm {
                    let name = self
                        .bot
                        .db
                        .get()
                        .guilds()
                        .unwrap_or_default()
                        .into_iter()
                        .find(|g| g.id == guild.to_string())
                        .map(|g| g.name)
                        .unwrap_or_else(|| "the server".into());
                    let card = Card::new(gb_core::Area::General)
                        .line(text.replace("{server}", &name).chars().take(1900).collect::<String>());
                    let _ = self.dm(u, &card).await;
                }
                self.http.remove_guild_member(guild, u).reason(&reason).await.map_err(|_| {
                    "I couldn't kick that member (they may have left, or I can't kick them).".to_string()
                })?;
            }
            Action::Counters { items } => self.refresh_counters(guild, &items).await,
            Action::Backfill { .. } => {} // started in `spawn`, which has the shared handle
            Action::Announce { channel, text, card, everyone, roles } => {
                let Ok(c) = channel.parse::<Id<ChannelMarker>>() else { return Ok(()) };
                let roles: Vec<Id<RoleMarker>> = roles.iter().filter_map(|r| r.parse().ok()).collect();
                let mentions = AllowedMentions {
                    parse: if everyone {
                        vec![twilight_model::channel::message::MentionType::Everyone]
                    } else {
                        Vec::new()
                    },
                    roles,
                    ..Default::default()
                };
                match card {
                    Some(card) => {
                        let parts = components(&card).map_err(|e| e.to_string())?;
                        self.http
                            .create_message(c)
                            .flags(flags(&card))
                            .components(&parts)
                            .allowed_mentions(Some(&mentions))
                            .await
                            .map_err(|e| post_refusal(c, &e))?;
                    }
                    None => {
                        self.http
                            .create_message(c)
                            .content(&text)
                            .allowed_mentions(Some(&mentions))
                            .await
                            .map_err(|e| post_refusal(c, &e))?;
                    }
                }
            }
            Action::StarCheck { message, emoji, skip_author, channel } => {
                let (Some(Ok(c)), Ok(m)) = (
                    channel.as_ref().map(|c| c.parse::<Id<ChannelMarker>>()),
                    message.parse::<Id<twilight_model::id::marker::MessageMarker>>(),
                ) else {
                    return Ok(());
                };
                let Some(msg) = async { self.http.message(c, m).await.ok()?.model().await.ok() }.await else {
                    return Ok(());
                };
                let chan = async { self.http.channel(c).await.ok()?.model().await.ok() }.await;
                let kind = reaction_of(&emoji);
                let (mut count, mut after) = (0i64, None);
                loop {
                    let req = self.http.reactions(c, m, &kind).limit(100);
                    let Ok(page) = (match after {
                        Some(a) => req.after(a).await,
                        None => req.await,
                    }) else {
                        return Ok(());
                    };
                    let Ok(users) = page.models().await else { return Ok(()) };
                    count += users.iter().filter(|u| !u.bot && !(skip_author && u.id == msg.author.id)).count() as i64;
                    after = users.last().map(|u| u.id);
                    if users.len() < 100 {
                        break;
                    }
                }
                let image = msg
                    .attachments
                    .iter()
                    .find(|a| a.content_type.as_deref().is_some_and(|t| t.starts_with("image/")))
                    .map(|a| a.url.clone());
                let info = gb_core::engagement::StarInfo {
                    channel: c.to_string(),
                    parent: chan.as_ref().and_then(|ch| ch.parent_id).map(|p| p.to_string()),
                    message: m.to_string(),
                    author: msg.author.id.to_string(),
                    author_name: self
                        .names
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .0
                        .get(&(guild.get(), msg.author.id.get()))
                        .cloned()
                        .or_else(|| msg.author.global_name.clone())
                        .unwrap_or_else(|| msg.author.name.clone()),
                    avatar: msg
                        .author
                        .avatar
                        .map(|h| format!("https://cdn.discordapp.com/avatars/{}/{h}.png?size=64", msg.author.id)),
                    author_bot: msg.author.bot,
                    nsfw: chan.as_ref().and_then(|ch| ch.nsfw).unwrap_or(false),
                    content: msg.content.clone(),
                    image,
                    url: format!("https://discord.com/channels/{guild}/{c}/{m}"),
                    at_ms: msg.timestamp.as_micros() / 1000,
                    count,
                };
                for a in self.bot.on_star(&guild.to_string(), &info) {
                    Box::pin(self.perform(guild, a)).await?;
                }
            }
            Action::Tts(cmd) => self.voice.tts(guild, cmd),
            Action::TtsInfo { .. } => {}
            Action::Fetch(f) => {
                use gb_core::integrations::Fetch as F;
                let g = guild.to_string();
                match *f {
                    F::Poll { key, provider, target } => {
                        let found = feeds::items(&self.web, &provider, &target).await;
                        for a in self.bot.feed_polled(&g, &key, found, now_ms()) {
                            Box::pin(self.perform(guild, a)).await?;
                        }
                    }
                    F::McSay { address, password, command } => {
                        if let Err(why) = rcon::run(&address, &password, &command).await {
                            eprintln!("Minecraft chat bridge: {why}");
                        }
                    }
                    other => eprintln!("A lookup was asked for outside a command: {other:?}"),
                }
            }
            Action::Later { .. }
            | Action::Quote(_)
            | Action::Roblox { .. }
            | Action::Translate { .. }
            | Action::RpGifs { .. }
            | Action::TenorKey { .. }
            | Action::Backup { .. } => {}
            // server setup asked for from the dashboard (a command or button is answered in `on_interaction`)
            Action::Setup(job) => {
                let _ = self.run_setup(guild, &job).await;
            }
            // /migrate is only ever answered in `on_interaction`
            Action::Migrate { .. } => {}
            Action::MoveServer { .. } => {}
            Action::LeaveServer => {
                self.http.leave_guild(guild).await.map_err(|e| e.to_string())?;
            }
            Action::Roles { user, add, remove, reason } => {
                let user = user_id(&user)?;
                for (roles, adding) in [(add, true), (remove, false)] {
                    for role in roles.iter().filter_map(|r| r.parse::<Id<RoleMarker>>().ok()) {
                        let done = if adding {
                            self.http.add_guild_member_role(guild, user, role).reason(&reason).await
                        } else {
                            self.http.remove_guild_member_role(guild, user, role).reason(&reason).await
                        };
                        if let Err(e) = done {
                            eprintln!("Could not change role {role} for {user} (is the bot's role above it?): {e}");
                        }
                    }
                }
            }
            Action::Dm { user, card, or_in } => {
                let to = user_id(&user)?;
                let sent = async {
                    let dm = self.http.create_private_channel(to).await.ok()?.model().await.ok()?;
                    let parts = components(&card).ok()?;
                    self.http
                        .create_message(dm.id)
                        .flags(MessageFlags::IS_COMPONENTS_V2)
                        .components(&parts)
                        .attachments(&files_of(&card))
                        .await
                        .ok()
                }
                .await
                .is_some();
                // closed DMs are normal; the card for the channel is used instead when there is one, and otherwise
                // the member is told the next time they use the bot in the server
                match (sent, or_in) {
                    (true, _) => self.bot.on_dm_sent(&guild.to_string(), &user),
                    (false, Some((channel, card))) => {
                        return Box::pin(self.perform(
                            guild,
                            Action::Send { channel, card: *card, ping: vec![user], roles: Vec::new() },
                        ))
                        .await
                    }
                    (false, None) => self.bot.on_dm_failed(&guild.to_string(), &user),
                }
            }
            Action::React { channel, message, emoji } => {
                if let (Ok(c), Ok(m)) = (channel.parse::<Id<ChannelMarker>>(), message.parse()) {
                    if let Err(e) = self.http.create_reaction(c, m, &reaction_of(&emoji)).await {
                        // the message is not in this channel (Discord: unknown message), or the emoji is not one it knows
                        let why = e.to_string();
                        if why.contains("10008")
                            || why.contains("Unknown Message")
                            || why.contains("10014")
                            || why.contains("Unknown Emoji")
                        {
                            self.bot.reaction_role_undo(&guild.to_string(), &message, &emoji);
                            return Err(if why.contains("10014") || why.contains("Unknown Emoji") {
                                "I could not use that emoji. Nothing was saved. Use a standard emoji or one from this server.".into()
                            } else {
                                "I could not find that message in this channel. Nothing was saved: run the command in the channel the message is in.".into()
                            });
                        }
                    }
                }
            }
            Action::OpenVoice { name, category, limit, note } => {
                let mut req = self
                    .http
                    .create_guild_channel(guild, &name)
                    .kind(twilight_model::channel::ChannelType::GuildVoice)
                    .user_limit(limit.min(99) as u16);
                let parent = category.and_then(|c| c.parse::<Id<ChannelMarker>>().ok());
                if let Some(p) = parent {
                    req = req.parent_id(p);
                }
                match req.await {
                    Ok(r) => {
                        if let Ok(c) = r.model().await {
                            for a in self.bot.on_channel_made(&guild.to_string(), &note, &c.id.to_string()) {
                                Box::pin(self.perform(guild, a)).await?;
                            }
                        }
                    }
                    Err(_) => {
                        for a in self.bot.on_voice_failed(&guild.to_string(), &note) {
                            Box::pin(self.perform(guild, a)).await?;
                        }
                        return Err("I couldn't create the voice channel (I need Manage Channels). The party was created without one.".into());
                    }
                }
            }
            Action::CountVotes { channel, message, emoji, skip } => {
                let (Ok(c), Ok(m)) = (
                    channel.parse::<Id<ChannelMarker>>(),
                    message.parse::<Id<twilight_model::id::marker::MessageMarker>>(),
                ) else {
                    return Ok(());
                };
                let kind = reaction_of(&emoji);
                let (mut votes, mut after) = (0i64, None);
                loop {
                    let req = self.http.reactions(c, m, &kind).limit(100);
                    let Ok(page) = (match after {
                        Some(a) => req.after(a).await,
                        None => req.await,
                    }) else {
                        return Ok(());
                    };
                    let Ok(users) = page.models().await else { return Ok(()) };
                    votes += users.iter().filter(|u| !u.bot && u.id.to_string() != skip).count() as i64;
                    after = users.last().map(|u| u.id);
                    if users.len() < 100 {
                        break;
                    }
                }
                for a in self.bot.clip_votes(&guild.to_string(), &message, votes) {
                    Box::pin(self.perform(guild, a)).await?;
                }
            }
            Action::SendText { channel, text, ping, roles, video_from, note } => {
                let Ok(c) = channel.parse::<Id<ChannelMarker>>() else { return Ok(()) };
                // an uploaded clip is uploaded again when it fits (Discord's file links stop working after a while)
                let mut files = Vec::new();
                if let Some((fc, fm)) = video_from {
                    if let (Ok(fc), Ok(fm)) =
                        (fc.parse::<Id<ChannelMarker>>(), fm.parse::<Id<twilight_model::id::marker::MessageMarker>>())
                    {
                        if let Ok(r) = self.http.message(fc, fm).await {
                            if let Ok(msg) = r.model().await {
                                let limit = 10u64 << 20;
                                let video = msg.attachments.iter().find(|a| {
                                    a.content_type.as_deref().is_some_and(|t| t.starts_with("video/"))
                                        || gb_core::clips::video_of(&[(a.filename.clone(), String::new(), 0)]).is_some()
                                });
                                if let Some(v) = video.filter(|v| {
                                    v.size <= limit
                                        && (v.url.starts_with("https://cdn.discordapp.com/")
                                            || v.url.starts_with("https://media.discordapp.net/"))
                                }) {
                                    if let Ok(Ok(r)) = tokio::time::timeout(
                                        std::time::Duration::from_secs(60),
                                        self.web.get(&v.url).send(),
                                    )
                                    .await
                                    {
                                        if r.status().is_success() {
                                            if let Ok(b) = r.bytes().await {
                                                files.push(twilight_model::http::attachment::Attachment::from_bytes(
                                                    v.filename.clone(),
                                                    b.to_vec(),
                                                    0,
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                let users: Vec<Id<UserMarker>> = ping.iter().filter_map(|u| u.parse().ok()).collect();
                let roles: Vec<Id<RoleMarker>> = roles.iter().filter_map(|r| r.parse().ok()).collect();
                let mentions = AllowedMentions { users, roles, ..Default::default() };
                let sent = self
                    .http
                    .create_message(c)
                    .content(&text)
                    .attachments(&files)
                    .allowed_mentions(Some(&mentions))
                    .await
                    .map_err(|e| post_refusal(c, &e))?;
                if let (Some(note), Ok(m)) = (note, sent.model().await) {
                    self.bot.on_posted(&guild.to_string(), &note, &m.id.to_string());
                    // a suggestion gets a thread to talk about it in (when the server wants that); if it cannot be made, the post stands
                    if let Some(name) = self.bot.thread_for_post(&guild.to_string(), &note) {
                        let name: String = name.chars().take(100).collect();
                        if let Err(e) = self
                            .http
                            .create_thread_from_message(c, m.id, &name)
                            .auto_archive_duration(twilight_model::channel::thread::AutoArchiveDuration::Week)
                            .await
                        {
                            eprintln!("suggestion thread: {e}");
                        }
                    }
                }
            }
            Action::DeleteMany { channel, messages } => {
                let Ok(c) = channel.parse::<Id<ChannelMarker>>() else { return Ok(()) };
                let ids: Vec<Id<twilight_model::id::marker::MessageMarker>> =
                    messages.iter().filter_map(|m| m.parse().ok()).take(100).collect();
                match ids.as_slice() {
                    [] => {}
                    [one] => {
                        self.bot.deleting(&one.to_string());
                        let _ = self.http.delete_message(c, *one).await;
                    }
                    many => {
                        for m in many {
                            self.bot.deleting(&m.to_string());
                        }
                        let _ = self.http.delete_messages(c, many).await;
                    }
                }
            }
            Action::Flash { channel, card, ping, after_secs } => {
                let Ok(c) = channel.parse::<Id<ChannelMarker>>() else { return Ok(()) };
                let parts = components(&card)?;
                let mentions = AllowedMentions {
                    parse: Vec::new(),
                    replied_user: false,
                    roles: Vec::new(),
                    users: ping.iter().filter_map(|u| u.parse::<Id<UserMarker>>().ok()).collect(),
                };
                let sent = self
                    .http
                    .create_message(c)
                    .flags(flags(&card))
                    .components(&parts)
                    .attachments(&files_of(&card))
                    .allowed_mentions(Some(&mentions))
                    .await
                    .map_err(|e| post_refusal(c, &e))?
                    .model()
                    .await
                    .map_err(|e| e.to_string())?;
                tokio::time::sleep(std::time::Duration::from_secs(after_secs.min(60) as u64)).await;
                self.bot.deleting(&sent.id.to_string());
                let _ = self.http.delete_message(c, sent.id).await;
            }
            Action::SaveRankBackground { member, name, url } => {
                // Discord's link works for about a day, so the picture is copied now and kept
                let r = tokio::time::timeout(std::time::Duration::from_secs(25), self.web.get(&url).send())
                    .await
                    .map_err(|_| "Discord did not hand over the background picture in time.".to_string())?
                    .map_err(|e| format!("The background picture could not be fetched: {e}"))?;
                if !r.status().is_success() {
                    return Err(format!("The background picture could not be fetched ({}).", r.status()));
                }
                let bytes = tokio::time::timeout(std::time::Duration::from_secs(25), r.bytes())
                    .await
                    .map_err(|_| "The background picture took too long to arrive.".to_string())?
                    .map_err(|e| e.to_string())?;
                self.bot.rank_background_saved(&guild.to_string(), &member, &name, &bytes, now_ms())?;
            }
            Action::Proxy { channel, thread, name, avatar, text, files, original, note } => {
                let Ok(ch) = channel.parse::<Id<ChannelMarker>>() else { return Ok(()) };
                let (hook, token) = match self.proxy_webhook(ch).await {
                    Ok(h) => h,
                    Err(why) => {
                        self.proxy_notice(ch, &why).await;
                        return Err(why);
                    }
                };
                // the pictures and files that came with the message are sent again (up to 8 MB in all)
                let mut attach = Vec::new();
                let mut total = 0u64;
                for (n, (file, url, size)) in files.iter().take(10).enumerate() {
                    if total + size > 8 << 20 {
                        break;
                    }
                    let Ok(r) = self.web.get(url).send().await else { continue };
                    let Ok(bytes) = r.bytes().await else { continue };
                    total += bytes.len() as u64;
                    attach.push(twilight_model::http::attachment::Attachment::from_bytes(
                        file.clone(),
                        bytes.to_vec(),
                        n as u64,
                    ));
                }
                // people may be pinged, but never roles or everyone
                let mentions = AllowedMentions {
                    parse: vec![twilight_model::channel::message::MentionType::Users],
                    replied_user: false,
                    roles: Vec::new(),
                    users: Vec::new(),
                };
                let mut req = self
                    .http
                    .execute_webhook(hook, &token)
                    .username(&name)
                    .content(&text)
                    .allowed_mentions(Some(&mentions))
                    .attachments(&attach);
                if let Some(a) = avatar.as_deref() {
                    req = req.avatar_url(a);
                }
                if let Some(t) = thread.as_deref().and_then(|t| t.parse::<Id<ChannelMarker>>().ok()) {
                    req = req.thread_id(t);
                }
                let sent = match req.wait().await {
                    Ok(r) => r.model().await.map_err(|e| e.to_string())?,
                    Err(e) => {
                        let why = format!("Could not send the proxied message in <#{ch}>: {e}");
                        self.proxy_notice(
                            ch,
                            &format!("I couldn't send that as **{name}**: {e}. Your message was left as it was."),
                        )
                        .await;
                        return Err(why);
                    }
                };
                self.bot.on_posted(&guild.to_string(), &note, &sent.id.to_string());
                // the original goes only now that the new message is up
                if let Some(m) =
                    original.as_deref().and_then(|m| m.parse::<Id<twilight_model::id::marker::MessageMarker>>().ok())
                {
                    let at = thread.as_deref().and_then(|t| t.parse::<Id<ChannelMarker>>().ok()).unwrap_or(ch);
                    self.bot.deleting(&m.to_string());
                    let _ = self.http.delete_message(at, m).await;
                }
            }
            Action::Delete { channel, message } => {
                if let (Ok(c), Ok(m)) = (channel.parse::<Id<ChannelMarker>>(), message.parse()) {
                    self.bot.deleting(&message);
                    let _ = self.http.delete_message(c, m).await;
                }
            }
            Action::Purge { channel, count, from, keep_pinned, progress, by } => {
                // not from a command (nothing to show progress on): it simply runs, and the log is told
                let (deleted, stopped) = self.run_purge(&channel, count, from.as_deref(), keep_pinned, &|_| {}).await;
                let (_, log) =
                    self.bot.on_purged(&guild.to_string(), &channel, &by, from.as_deref(), deleted, stopped, progress);
                for a in log {
                    let _ = Box::pin(self.perform(guild, a)).await;
                }
            }
            Action::PurgeStop { channel } => {
                if let Some(job) = self.purges.lock().unwrap_or_else(|p| p.into_inner()).get(&channel) {
                    job.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            Action::RecreateChannel { channel, by } => {
                let c = channel.parse::<Id<ChannelMarker>>().map_err(|_| "That channel is gone.".to_string())?;
                let old = self
                    .http
                    .channel(c)
                    .await
                    .map_err(|e| post_refusal(c, &e))?
                    .model()
                    .await
                    .map_err(|e| e.to_string())?;
                let name = old.name.clone().unwrap_or_else(|| "channel".into());
                let overwrites = old.permission_overwrites.clone().unwrap_or_default();
                let mut req = self
                    .http
                    .create_guild_channel(guild, &name)
                    .kind(old.kind)
                    .permission_overwrites(&overwrites)
                    .reason("Purge all");
                if let Some(t) = old.topic.as_deref().filter(|t| !t.is_empty()) {
                    req = req.topic(t);
                }
                if let Some(p) = old.parent_id {
                    req = req.parent_id(p);
                }
                if let Some(pos) = old.position {
                    req = req.position(pos as u64);
                }
                if let Some(n) = old.nsfw {
                    req = req.nsfw(n);
                }
                if let Some(r) = old.rate_limit_per_user {
                    req = req.rate_limit_per_user(r);
                }
                let fresh = req
                    .await
                    .map_err(|_| "I couldn't recreate the channel. I need **Manage Channels**.".to_string())?
                    .model()
                    .await
                    .map_err(|e| e.to_string())?;
                self.http
                    .delete_channel(c)
                    .reason("Purge all (recreated)")
                    .await
                    .map_err(|_| format!("The new channel is made, but I couldn't delete the old one (<#{c}>)."))?;
                for a in self.bot.on_recreated(&guild.to_string(), &c.to_string(), &fresh.id.to_string(), &name, &by) {
                    let _ = Box::pin(self.perform(guild, a)).await;
                }
            }
            Action::Kick { user, reason, .. } => {
                self.http
                    .remove_guild_member(guild, user_id(&user)?)
                    .reason(&reason)
                    .await
                    .map_err(|_| NO.to_string())?;
            }
            Action::Ban { user, reason, delete_days, .. } => {
                self.http
                    .create_ban(guild, user_id(&user)?)
                    .delete_message_seconds(delete_days.min(7) * 86400)
                    .reason(&reason)
                    .await
                    .map_err(|_| NO.to_string())?;
            }
            Action::Unban { user, reason, .. } => {
                self.http.delete_ban(guild, user_id(&user)?).reason(&reason).await.map_err(|_| {
                    "Discord refused. They may not be banned, or I'm missing the Ban Members permission.".to_string()
                })?;
            }
            Action::Timeout { user, until_ms, reason, .. } => {
                let until = match until_ms {
                    Some(ms) => Some(twilight_model::util::Timestamp::from_secs(ms / 1000).map_err(|e| e.to_string())?),
                    None => None,
                };
                self.http
                    .update_guild_member(guild, user_id(&user)?)
                    .communication_disabled_until(until)
                    .reason(&reason)
                    .await
                    .map_err(|_| NO.to_string())?;
            }
            Action::Music { cmd, slot } => match cmd {
                // a lookup nobody is waiting on (from a button whose answer has gone): the songs are queued all the same
                gb_core::music::MusicCmd::Resolve { query, by, .. } => {
                    let found = self.voice.resolve(&query).await;
                    for action in
                        self.bot.on_music_found(&guild.to_string(), slot, &by, found, now_ms()).into_iter().skip(1)
                    {
                        Box::pin(self.perform(guild, action)).await.ok();
                    }
                }
                gb_core::music::MusicCmd::Lyrics { .. } => {}
                mut cmd => {
                    // a song uploaded to Discord (kept in a playlist) plays from a fresh link: Discord's run out
                    let tracks: Vec<&mut gb_core::music::Track> = match &mut cmd {
                        gb_core::music::MusicCmd::Play { track, .. } => vec![&mut **track],
                        gb_core::music::MusicCmd::Preload { track, later, .. } => {
                            track.iter_mut().map(|t| &mut **t).chain(later.iter_mut()).collect()
                        }
                        _ => Vec::new(),
                    };
                    for t in tracks {
                        if let Some(u) = t.url.clone().filter(|u| is_discord_upload(u)) {
                            t.url = Some(self.fresh_link(&u).await);
                        }
                        // BandLab's file addresses run out too: ask BandLab again for a song that waited
                        if t.site.as_deref() == Some("BandLab") {
                            if let Some(page) = t.page.clone() {
                                if let Ok(fresh) = crate::lookup::bandlab(&self.web, &page).await {
                                    t.url = fresh.url;
                                }
                            }
                        }
                    }
                    self.voice_for(slot).send(guild, cmd)
                }
            },
            Action::Reply { .. } | Action::Update { .. } | Action::FollowUp { .. } => {} // answers to a command or button (see `on_interaction`)
        }
        Ok(())
    }
    /// The server's layout as Good Boy 3's backup snapshot: roles (not @everyone or ones an integration manages),
    /// categories and channels with their role permissions, kept by name so a restore can put them back.
    async fn layout(&self, guild: Id<GuildMarker>) -> Result<serde_json::Value, String> {
        let roles = self
            .http
            .roles(guild)
            .await
            .map_err(|e| format!("I couldn't read the roles: {e}"))?
            .models()
            .await
            .map_err(|e| e.to_string())?;
        let channels = self
            .http
            .guild_channels(guild)
            .await
            .map_err(|e| format!("I couldn't read the channels: {e}"))?
            .models()
            .await
            .map_err(|e| e.to_string())?;
        let name =
            async { self.http.guild(guild).await.ok()?.model().await.ok().map(|g| g.name) }.await.unwrap_or_default();
        let role_name = |id: u64| {
            if id == guild.get() {
                Some("@everyone".to_string())
            } else {
                roles.iter().find(|r| r.id.get() == id).map(|r| r.name.clone())
            }
        };
        let mut kept: Vec<_> = roles.iter().filter(|r| r.id != guild.cast() && !r.managed).collect();
        kept.sort_by_key(|r| std::cmp::Reverse(r.position));
        #[allow(deprecated)]
        let roles_json: Vec<serde_json::Value> = kept.iter().map(|r| json!({ "id": r.id.to_string(), "name": r.name, "color": r.color, "hoist": r.hoist, "mentionable": r.mentionable, "permissions": r.permissions.bits().to_string(), "position": r.position })).collect();
        let other: Vec<&str> =
            roles.iter().filter(|r| r.managed || r.id == guild.cast()).map(|r| r.name.as_str()).collect();
        let kinds = gb_core::backup::KINDS;
        let mut chans: Vec<_> = channels.iter().filter(|c| kinds.contains(&(u8::from(c.kind) as i64))).collect();
        chans.sort_by_key(|c| c.position.unwrap_or(0));
        use twilight_model::channel::permission_overwrite::PermissionOverwriteType as T;
        let channels_json: Vec<serde_json::Value> = chans.iter().map(|c| {
            let parent = c.parent_id.and_then(|p| channels.iter().find(|x| x.id == p).and_then(|x| x.name.clone()));
            let overwrites: Vec<serde_json::Value> = c.permission_overwrites.iter().flatten().filter(|o| o.kind == T::Role).filter_map(|o| Some(json!({ "role": role_name(o.id.get())?, "allow": o.allow.bits().to_string(), "deny": o.deny.bits().to_string() }))).collect();
            let last = c.last_message_id.map(|m| ((m.get() >> 22) + 1_420_070_400_000) as i64);
            json!({ "id": c.id.to_string(), "parentId": c.parent_id.map(|p| p.to_string()), "lastMessage": last, "name": c.name, "type": u8::from(c.kind), "parent": parent, "position": c.position.unwrap_or(0), "topic": c.topic, "nsfw": c.nsfw.unwrap_or(false), "slowmode": c.rate_limit_per_user.unwrap_or(0), "bitrate": c.bitrate, "userLimit": c.user_limit, "overwrites": overwrites })
        }).collect();
        let everyone = roles.iter().find(|r| r.id == guild.cast()).map(|r| r.permissions.bits()).unwrap_or(0);
        Ok(
            json!({ "version": 1, "guildName": name, "at": now_ms(), "everyone": everyone.to_string(), "roles": roles_json, "otherRoles": other, "channels": channels_json }),
        )
    }
    /// Reads what /migrate needs from a server: its bots, roles, channels, recent messages (up to
    /// `gb_core::migrate::PER_CHANNEL` in each channel and thread), bans, roles bots gave new members, and MEE6's public
    /// leaderboard. Only reads; nothing in the server changes. Progress is shown on the answer as it goes.
    async fn migrate_read(&self, guild: Id<GuildMarker>, token: &str) -> gb_core::migrate::ScanInput {
        use gb_core::migrate::{Mee6Player, ScanInput, ScanMsg, MEE6_ID, PER_CHANNEL, TIME_BUDGET_MS};
        use twilight_model::channel::{
            message::{Component as C, EmojiReactionType as E},
            ChannelType as T,
        };
        let started = now_ms();
        let mut input = ScanInput::default();
        if let Some(g) = async { self.http.guild(guild).with_counts(true).await.ok()?.model().await.ok() }.await {
            input.server = g.name.clone();
            input.members = g.approximate_member_count.unwrap_or(0);
        }
        let mut joined: HashMap<String, i64> = HashMap::new();
        let mut after = None;
        loop {
            let req = self.http.guild_members(guild).limit(1000);
            let Ok(page) = (match after {
                Some(a) => req.after(a).await,
                None => req.await,
            }) else {
                break;
            };
            let Ok(list) = page.models().await else { break };
            for m in &list {
                if m.user.bot {
                    input.bots.push((m.user.id.to_string(), m.user.name.clone()));
                }
                if let Some(t) = m.joined_at {
                    joined.insert(m.user.id.to_string(), t.as_micros() / 1000);
                }
            }
            after = list.last().map(|m| m.user.id);
            if list.len() < 1000 {
                break;
            }
        }
        if let Some(rs) = async { self.http.roles(guild).await.ok()?.models().await.ok() }.await {
            input.roles = rs.iter().map(|r| (r.id.to_string(), r.name.clone(), r.managed)).collect();
        }
        let mut text = Vec::new();
        if let Some(cs) = async { self.http.guild_channels(guild).await.ok()?.models().await.ok() }.await {
            for c in &cs {
                let name = c.name.clone().unwrap_or_default();
                match c.kind {
                    T::GuildText | T::GuildAnnouncement => text.push((c.id, name)),
                    T::GuildVoice | T::GuildStageVoice => input.voice.push((c.id.to_string(), name)),
                    _ => {}
                }
            }
        }
        if let Some(t) = async { self.http.active_threads(guild).await.ok()?.model().await.ok() }.await {
            for c in t.threads {
                text.push((c.id, c.name.unwrap_or_default()));
            }
        }
        input.channels = text.iter().map(|(i, n)| (i.to_string(), n.clone())).collect();
        input.total_channels = text.len();
        let me = self.me.to_string();
        let old: std::collections::HashSet<String> =
            gb_core::migrate::old_bots(&input.bots, Some(&me)).into_iter().map(|b| b.0).collect();
        let emoji = |e: &E| match e {
            E::Custom { id, name, animated } => (
                format!("<{}:{}:{id}>", if *animated { "a" } else { "" }, name.clone().unwrap_or_else(|| "e".into())),
                id.to_string(),
            ),
            E::Unicode { name } => (name.clone(), name.clone()),
        };
        let mut last_note = started;
        if !old.is_empty() {
            for (n, (cid, cname)) in text.iter().enumerate() {
                if now_ms() - started > TIME_BUDGET_MS {
                    input.stopped_early = true;
                    break;
                }
                if now_ms() - last_note > 15_000 {
                    last_note = now_ms();
                    let note = Card::new(gb_core::Area::General).line(format!("🔁 Reading the server… {n} of {} channels done (now #{cname}), {} messages so far. This can take a few minutes; nothing changes yet.", text.len(), input.messages.len())).private();
                    if let Ok(parts) = components(&note) {
                        let _ = self
                            .http
                            .interaction(self.app)
                            .update_response(token)
                            .flags(MessageFlags::IS_COMPONENTS_V2)
                            .components(Some(&parts))
                            .await;
                    }
                }
                let (mut before, mut got, mut readable) = (None, 0usize, true);
                while got < PER_CHANNEL {
                    let req = self.http.channel_messages(*cid).limit(100);
                    let page = match before {
                        Some(b) => req.before(b).await,
                        None => req.await,
                    };
                    let Ok(page) = page else {
                        readable = got > 0;
                        break;
                    };
                    let Ok(list) = page.models().await else {
                        readable = got > 0;
                        break;
                    };
                    if list.is_empty() {
                        break;
                    }
                    before = list.iter().min_by_key(|m| m.timestamp.as_micros()).map(|m| m.id);
                    got += list.len();
                    for m in &list {
                        let mut embed_text = Vec::new();
                        for e in &m.embeds {
                            embed_text.extend(
                                [e.author.as_ref().map(|a| a.name.clone()), e.title.clone(), e.description.clone()]
                                    .into_iter()
                                    .flatten(),
                            );
                            for f in &e.fields {
                                embed_text.push(format!("{}\n{}", f.name, f.value));
                            }
                            if let Some(f) = &e.footer {
                                embed_text.push(f.text.clone());
                            }
                        }
                        let mut comps = Vec::new();
                        let walk = |c: &C, comps: &mut Vec<gb_core::migrate::Part>| match c {
                            C::Button(b) => {
                                let e = b.emoji.as_ref().map(emoji);
                                comps.push((
                                    b.custom_id.clone().unwrap_or_default(),
                                    b.label.clone(),
                                    e.as_ref().map(|x| x.0.clone()),
                                    e.map(|x| x.1),
                                ));
                            }
                            C::SelectMenu(sm) => {
                                for o in sm.options.iter().flatten() {
                                    let e = o.emoji.as_ref().map(emoji);
                                    comps.push((
                                        o.value.clone(),
                                        Some(o.label.clone()),
                                        e.as_ref().map(|x| x.0.clone()),
                                        e.map(|x| x.1),
                                    ));
                                }
                            }
                            _ => {}
                        };
                        for c in &m.components {
                            if let C::ActionRow(row) = c {
                                for x in &row.components {
                                    walk(x, &mut comps);
                                }
                            } else {
                                walk(c, &mut comps);
                            }
                        }
                        #[allow(deprecated)]
                        let used = m.interaction.as_ref().map(|x| x.name.clone());
                        input.messages.push(ScanMsg {
                            id: m.id.to_string(),
                            channel: cid.to_string(),
                            author: m.author.id.to_string(),
                            author_bot: m.author.bot,
                            at: m.timestamp.as_micros() / 1000,
                            content: m.content.clone(),
                            embed_text: embed_text.join("\n"),
                            embed_title: m.embeds.first().and_then(|e| e.title.clone()),
                            embed_description: m.embeds.first().and_then(|e| e.description.clone()),
                            reactions: m.reactions.iter().map(|r| emoji(&r.emoji).1).collect(),
                            components: comps,
                            reply_to: m.reference.as_ref().and_then(|r| r.message_id).map(|x| x.to_string()),
                            used,
                        });
                    }
                    if list.len() < 100 {
                        break;
                    }
                }
                if !readable {
                    input.unreadable.push(cid.to_string());
                } else {
                    input.scanned_channels += 1;
                }
            }
            // roles an old bot gave people within a minute of them joining (from the audit log)
            if let Some(log) = async {
                self.http
                    .audit_log(guild)
                    .action_type(twilight_model::guild::audit_log::AuditLogEventType::MemberRoleUpdate)
                    .limit(100)
                    .await
                    .ok()?
                    .model()
                    .await
                    .ok()
            }
            .await
            {
                let mut count: HashMap<String, u32> = HashMap::new();
                for e in &log.entries {
                    if !e.user_id.is_some_and(|u| old.contains(&u.to_string())) {
                        continue;
                    }
                    let (Some(t), Some(target)) =
                        (joined.get(&e.target_id.map(|t| t.to_string()).unwrap_or_default()), e.target_id)
                    else {
                        continue;
                    };
                    let _ = target;
                    let at = ((e.id.get() >> 22) + 1_420_070_400_000) as i64;
                    if (at - t).abs() > 60_000 {
                        continue;
                    }
                    for c in &e.changes {
                        if let twilight_model::guild::audit_log::AuditLogChange::RoleAdded { new, .. } = c {
                            for r in new {
                                *count.entry(r.id.to_string()).or_default() += 1;
                            }
                        }
                    }
                }
                input.join_roles = count.into_iter().collect();
            }
            let mut after = None;
            loop {
                let req = self.http.bans(guild).limit(1000);
                let Ok(page) = (match after {
                    Some(a) => req.after(a).await,
                    None => req.await,
                }) else {
                    break;
                };
                let Ok(list) = page.models().await else { break };
                for b in &list {
                    input.bans.push((b.user.id.to_string(), b.user.name.clone(), b.reason.clone()));
                }
                after = list.last().map(|b| b.user.id);
                if list.len() < 1000 || input.bans.len() >= 5000 {
                    break;
                }
            }
            // MEE6's levels, from its public leaderboard (only works when the server made it public)
            if old.contains(MEE6_ID) {
                let mut players = Vec::new();
                let mut said = None;
                for page in 0..10 {
                    let url = format!("https://mee6.xyz/api/plugins/levels/leaderboard/{guild}?limit=1000&page={page}");
                    let r = match tokio::time::timeout(
                        std::time::Duration::from_secs(15),
                        self.web.get(&url).header("Accept", "application/json").send(),
                    )
                    .await
                    {
                        Ok(Ok(r)) => r,
                        Ok(Err(e)) => {
                            said = Some(e.to_string());
                            break;
                        }
                        Err(_) => {
                            said = Some("timeout".into());
                            break;
                        }
                    };
                    if matches!(r.status().as_u16(), 401 | 403 | 404) {
                        said = Some("private".into());
                        break;
                    }
                    if !r.status().is_success() {
                        said = Some(format!("HTTP {}", r.status().as_u16()));
                        break;
                    }
                    let Ok(d) = r.json::<serde_json::Value>().await else {
                        said = Some("bad answer".into());
                        break;
                    };
                    let list = d["players"].as_array().cloned().unwrap_or_default();
                    for p in &list {
                        let id = p["id"].as_str().map(str::to_string).unwrap_or_default();
                        if id.len() < 17 || !id.bytes().all(|b| b.is_ascii_digit()) {
                            continue;
                        }
                        players.push(Mee6Player {
                            id,
                            name: p["username"].as_str().unwrap_or("").chars().take(40).collect(),
                            xp: p["xp"].as_i64().unwrap_or(0).max(0),
                            level: p["level"].as_i64().unwrap_or(0),
                            messages: p["message_count"].as_i64().unwrap_or(0),
                        });
                    }
                    if list.len() < 1000 {
                        break;
                    }
                }
                input.mee6 =
                    Some(if players.is_empty() { Err(said.unwrap_or_else(|| "empty".into())) } else { Ok(players) });
            }
        }
        input
    }
    /// One step of server setup. The card is the answer for whoever asked; what happened is also kept for the dashboard.
    async fn run_setup(&self, guild: Id<GuildMarker>, job: &gb_core::SetupJob) -> Card {
        use gb_core::SetupStep as S;
        let g = guild.to_string();
        let warn = |t: String| Card::new(gb_core::Area::General).line(format!("⚠️ {t}")).private();
        let layout = match self.layout(guild).await {
            Ok(l) => l,
            Err(why) => {
                self.bot.setup_note(&g, "error", &why, now_ms());
                return warn(why);
            }
        };
        match &job.step {
            S::Plan(t) => {
                self.bot.setup_plan(t, &layout, &job.by).unwrap_or_else(|| warn("I don't know that layout.".into()))
            }
            S::Scan => self.bot.setup_scan(&g, &layout, now_ms(), &job.by).0,
            S::Build(t) => self.setup_build(guild, t, &layout).await,
            S::Fix(what) => {
                let plan = self.bot.setup_fix(&g, what, &layout);
                let mut text = plan.text.clone();
                if let Some(t) = plan.build {
                    return self.setup_build(guild, t, &layout).await;
                }
                for a in plan.actions {
                    if let Err(e) = Box::pin(self.perform(guild, a)).await {
                        text.push_str(&format!(" ({e})"));
                    }
                }
                if plan.everyone_remove != 0 {
                    let now = layout["everyone"].as_str().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
                    let keep = twilight_model::guild::Permissions::from_bits_truncate(now & !plan.everyone_remove);
                    if let Err(e) = self
                        .http
                        .update_role(guild, guild.cast())
                        .permissions(keep)
                        .reason("Server check: take risky permissions off everyone")
                        .await
                    {
                        text = format!("I couldn't change @everyone: {e}. The bot needs Manage Roles, and its role must be above the one it changes.");
                    }
                }
                self.bot.setup_note(&g, what, &text, now_ms());
                Card::new(gb_core::Area::General).line(format!("✅ {text}")).private()
            }
        }
    }
    /// Makes what a layout needs, connects the bot to it, and posts the rules and ticket buttons.
    async fn setup_build(&self, guild: Id<GuildMarker>, tid: &str, layout: &serde_json::Value) -> Card {
        let g = guild.to_string();
        let Some((roles, channels)) = self.bot.setup_missing(tid, layout) else {
            return Card::new(gb_core::Area::General).line("⚠️ I don't know that layout.").private();
        };
        let (r, c, failed) = self.restore(guild, &roles, &channels, "Server setup").await;
        // what is in the server now, by name, so the bot can be connected to it
        let mut built = gb_core::setup::Built::default();
        if let Ok(rs) = self.http.roles(guild).await {
            if let Ok(rs) = rs.models().await {
                built.roles = rs.iter().map(|x| (x.name.clone(), x.id.to_string())).collect();
            }
        }
        if let Ok(cs) = self.http.guild_channels(guild).await {
            if let Ok(cs) = cs.models().await {
                built.channels = cs
                    .iter()
                    .filter_map(|x| {
                        Some((
                            x.name.clone()?,
                            x.parent_id.and_then(|p| cs.iter().find(|y| y.id == p)).and_then(|p| p.name.clone()),
                            x.id.to_string(),
                        ))
                    })
                    .collect();
            }
        }
        let (actions, wired) = self.bot.setup_wire(&g, tid, &built);
        for a in actions {
            let _ = Box::pin(self.perform(guild, a)).await;
        }
        let card = self.bot.setup_built_card(tid, (r, c), &failed, &wired);
        self.bot.setup_note(
            &g,
            "build",
            &format!(
                "Added {r} roles and {c} channels{}. {}",
                if failed.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", {} failed ({})",
                        failed.len(),
                        failed.iter().take(3).cloned().collect::<Vec<_>>().join("; ")
                    )
                },
                wired.join("; ")
            ),
            now_ms(),
        );
        card
    }
    /// Puts back what a backup has and the server doesn't (Good Boy 3's restore): roles lowest first, then
    /// categories, then channels inside them. Gives (roles added, channels added, what failed).
    async fn restore(
        &self,
        guild: Id<GuildMarker>,
        roles: &[serde_json::Value],
        channels: &[serde_json::Value],
        reason: &str,
    ) -> (usize, usize, Vec<String>) {
        let (mut r_done, mut c_done, mut failed) = (0, 0, Vec::new());
        for r in roles.iter().rev() {
            let name = r["name"].as_str().unwrap_or("role");
            let perms = twilight_model::guild::Permissions::from_bits_truncate(
                r["permissions"].as_str().and_then(|p| p.parse().ok()).unwrap_or(0),
            );
            let req = self
                .http
                .create_role(guild)
                .name(name)
                .color(r["color"].as_u64().unwrap_or(0) as u32)
                .hoist(r["hoist"].as_bool().unwrap_or(false))
                .mentionable(r["mentionable"].as_bool().unwrap_or(false))
                .permissions(perms)
                .reason(reason);
            match req.await {
                Ok(_) => r_done += 1,
                Err(e) => failed.push(format!("role {name}: {e}")),
            }
        }
        let now_roles = async { self.http.roles(guild).await.ok()?.models().await.ok() }.await.unwrap_or_default();
        let role_id = |name: &str| {
            if name == "@everyone" {
                Some(guild.get())
            } else {
                now_roles.iter().find(|r| r.name == name).map(|r| r.id.get())
            }
        };
        let (cats, rest): (Vec<_>, Vec<_>) = channels.iter().partition(|c| c["type"] == 4);
        for c in cats.into_iter().chain(rest) {
            let name = c["name"].as_str().unwrap_or("channel");
            let existing =
                async { self.http.guild_channels(guild).await.ok()?.models().await.ok() }.await.unwrap_or_default();
            let parent = c["parent"].as_str().and_then(|p| {
                existing
                    .iter()
                    .find(|x| {
                        x.kind == twilight_model::channel::ChannelType::GuildCategory && x.name.as_deref() == Some(p)
                    })
                    .map(|x| x.id)
            });
            let over: Vec<twilight_model::channel::permission_overwrite::PermissionOverwrite> = c["overwrites"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| {
                    Some(twilight_model::channel::permission_overwrite::PermissionOverwrite {
                        id: Id::<twilight_model::id::marker::GenericMarker>::new_checked(role_id(
                            o["role"].as_str()?,
                        )?)?,
                        kind: twilight_model::channel::permission_overwrite::PermissionOverwriteType::Role,
                        allow: twilight_model::guild::Permissions::from_bits_truncate(
                            o["allow"].as_str()?.parse().ok()?,
                        ),
                        deny: twilight_model::guild::Permissions::from_bits_truncate(o["deny"].as_str()?.parse().ok()?),
                    })
                })
                .collect();
            let kind = twilight_model::channel::ChannelType::from(c["type"].as_u64().unwrap_or(0) as u8);
            let mut req = self
                .http
                .create_guild_channel(guild, name)
                .kind(kind)
                .permission_overwrites(&over)
                .nsfw(c["nsfw"].as_bool().unwrap_or(false));
            if let Some(p) = parent {
                req = req.parent_id(p);
            }
            if let Some(t) = c["topic"].as_str() {
                req = req.topic(t);
            }
            if let Some(n) = c["slowmode"].as_u64().filter(|n| *n > 0) {
                req = req.rate_limit_per_user(n as u16);
            }
            if let Some(b) = c["bitrate"].as_u64() {
                req = req.bitrate(b as u32);
            }
            if let Some(u) = c["userLimit"].as_u64() {
                req = req.user_limit(u as u16);
            }
            match req.reason(reason).await {
                Ok(_) => c_done += 1,
                Err(e) => failed.push(format!("#{name}: {e}")),
            }
        }
        (r_done, c_done, failed)
    }
    /// A member's DM: to the one server it can go to, or they pick (Good Boy 3's modmail routing).
    async fn modmail_dm(self: Arc<Self>, dm: PendingDm) {
        let guilds: Vec<String> = self.bot.db.get().guilds().unwrap_or_default().into_iter().map(|g| g.id).collect();
        let candidates = self.bot.modmail_servers(&dm.0.id, &guilds);
        let mut servers = Vec::new();
        for (g, name, open) in candidates {
            let known =
                self.member_roles.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&format!("{g}:{}", dm.0.id));
            let member = known
                || match (g.parse::<Id<GuildMarker>>(), dm.0.id.parse::<Id<UserMarker>>()) {
                    (Ok(gid), Ok(uid)) => self.http.guild_member(gid, uid).await.is_ok(),
                    _ => false,
                };
            if member {
                servers.push((g, name, open));
            }
        }
        if servers.is_empty() {
            return;
        }
        let open: Vec<_> = servers.iter().filter(|s| s.2).collect();
        let target = if open.len() == 1 {
            Some(open[0].0.clone())
        } else if servers.len() == 1 {
            Some(servers[0].0.clone())
        } else {
            None
        };
        match target {
            Some(g) => self.modmail_deliver(&g, &dm).await,
            None => {
                let dm_channel = dm.3.clone();
                self.mm_pending.lock().unwrap_or_else(|p| p.into_inner()).insert(dm.0.id.parse().unwrap_or(0), dm);
                let options = servers
                    .iter()
                    .take(25)
                    .map(|(g, name, _)| (name.chars().take(100).collect(), g.clone(), None))
                    .collect();
                let card = Card::new(gb_core::Area::General).line("Which server's staff is this for?").select(
                    gb_core::Select {
                        id: "mmpick".into(),
                        placeholder: "Pick a server".into(),
                        min: 1,
                        max: 1,
                        options,
                    },
                );
                if let (Ok(c), Ok(parts)) = (dm_channel.parse::<Id<ChannelMarker>>(), components(&card)) {
                    let _ = self.http.create_message(c).flags(MessageFlags::IS_COMPONENTS_V2).components(&parts).await;
                }
            }
        }
    }
    async fn modmail_deliver(self: &Arc<Self>, guild: &str, dm: &PendingDm) {
        let Ok(gid) = guild.parse::<Id<GuildMarker>>() else { return };
        let ev = gb_core::modmail::Dm {
            member: &dm.0,
            text: &dm.1,
            files: &dm.2,
            dm_channel: &dm.3,
            message: &dm.4,
            at: dm.5,
        };
        for action in self.bot.on_dm(guild, &ev) {
            self.spawn(gid, action);
        }
    }
    /// /server move on the old bot: the server's data, locked with a new code, goes to the website. A watcher then
    /// waits (up to an hour and a bit) for the new bot to fetch it, deletes this copy, tells the admin and leaves.
    async fn move_out(self: &Arc<Self>, guild: Id<GuildMarker>, by: &str) -> Result<Card, String> {
        let g = guild.to_string();
        let mut package = self.bot.db.get().export_server(&g, now_ms()).map_err(|e| e.to_string())?;
        // pictures, rank backgrounds, greeting images and songs go too, as much as fits
        let (files, left) = self.bot.server_files(&g, gb_core::servermove::FILES_MOST);
        package["files"] = files;
        let code = servermove::new_code()?;
        let key = servermove::tidy(&code).ok_or("Could not make a code.")?;
        let locked = servermove::lock(&key, &serde_json::to_vec(&package).map_err(|e| e.to_string())?)?;
        let id = servermove::id(&key);
        let url = format!("{}/v1/goodboy/move/{id}", servermove::site());
        let r = self
            .web
            .put(&url)
            .header("Content-Type", "application/octet-stream")
            .header("X-Move-Check", servermove::proof_check(&key))
            .body(locked)
            .timeout(std::time::Duration::from_secs(120))
            .send()
            .await
            .map_err(|_| "I couldn't reach the Basic Ghost Labs website. Try again in a minute.".to_string())?;
        if !r.status().is_success() {
            let why = r
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string))
                .unwrap_or_else(|| "The website said no.".into());
            return Err(why);
        }
        let (link, by) = (self.clone(), by.to_string());
        tokio::spawn(async move {
            let status = format!("{url}/status");
            for _ in 0..140 {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                let Ok(r) = link.web.get(&status).send().await else { continue };
                let Ok(v) = r.json::<serde_json::Value>().await else { continue };
                if v["done"] == true {
                    let g = guild.to_string();
                    if link.bot.moved_out(&g).is_ok() {
                        let card = Card::new(gb_core::Area::General).line("📦 Your server's data reached its new bot, so I deleted my copy and left the server. Thanks for using me!");
                        link.spawn(guild, Action::Dm { user: by.clone(), card, or_in: None });
                        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                        let _ = link.http.leave_guild(guild).await;
                    }
                    return;
                }
                if v["waiting"] == false {
                    return;
                } // the hour ran out and nobody fetched it: nothing changes here
            }
        });
        let mut card = gb_core::Bot::move_code_card(&code);
        if !left.is_empty() {
            card = card.line(format!(
                "-# {} too big to send this way and stay with me: {}. Copy them across by hand if you need them.",
                if left.len() == 1 { "One file is".to_string() } else { format!("{} files are", left.len()) },
                left.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        Ok(card)
    }
    /// /server move with a code on the new bot: the data is fetched, opened and saved in place of what this bot had.
    async fn move_in(self: &Arc<Self>, guild: Id<GuildMarker>, code: &str) -> Result<Card, String> {
        if code.trim().eq_ignore_ascii_case("undo") {
            let (card, actions) = self.bot.restore_kept(&guild.to_string())?;
            for a in actions {
                self.spawn(guild, a);
            }
            return Ok(card);
        }
        let key =
            servermove::tidy(code).ok_or("That doesn't look like a move code. It looks like GB-ABCD-EFGH-JKLM.")?;
        let url = format!("{}/v1/goodboy/move/{}", servermove::site(), servermove::id(&key));
        let r = self
            .web
            .get(&url)
            .timeout(std::time::Duration::from_secs(120))
            .send()
            .await
            .map_err(|_| "I couldn't reach the Basic Ghost Labs website. Try again in a minute.".to_string())?;
        if !r.status().is_success() {
            return Err(r
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string))
                .unwrap_or_else(|| "No server is waiting with that code.".into()));
        }
        let bytes = r
            .bytes()
            .await
            .map_err(|_| "The data didn't arrive whole. Make a new code on the old bot and try again.".to_string())?;
        let package: serde_json::Value = serde_json::from_slice(&servermove::unlock(&key, &bytes)?)
            .map_err(|_| "That data could not be read.".to_string())?;
        let g = guild.to_string();
        let moved = self.bot.db.get().import_server(&g, &package)?;
        let files = self.bot.put_server_files(&g, &package["files"]);
        let (mut card, actions) = self.bot.moved_in(&g, moved.rows);
        for a in actions {
            self.spawn(guild, a);
        }
        if files > 0 {
            card = card.line(format!(
                "-# {} came across too.",
                if files == 1 { "One file".to_string() } else { format!("{files} files") }
            ));
        }
        // only now, with everything saved here, is the old bot told it may let go of its copy
        let mut told = false;
        for wait in [0u64, 5, 20] {
            tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
            let r = self
                .web
                .post(format!("{url}/done"))
                .json(&serde_json::json!({ "proof": servermove::proof(&key) }))
                .timeout(std::time::Duration::from_secs(30))
                .send()
                .await;
            if r.is_ok_and(|r| r.status().is_success()) {
                told = true;
                break;
            }
        }
        if !told {
            card = card.line("⚠️ I couldn't tell the old bot the move is finished, so it stays in the server with its copy. Remove it by hand once you've checked everything is here.");
        }
        Ok(card)
    }
    /// A server's invites now (None when the bot may not read them: it needs Manage Server).
    async fn read_invites(&self, guild: Id<GuildMarker>) -> Option<HashMap<String, gb_core::invites::Invite>> {
        let list = self.http.guild_invites(guild).await.ok()?.models().await.ok()?;
        Some(
            list.into_iter()
                .map(|i| (i.code, (i.uses.unwrap_or(0), i.inviter.map(|u| u.id.to_string()), i.max_uses.unwrap_or(0))))
                .collect(),
        )
    }
    /// Someone joined: which invite they used, from the counts before and after (as Good Boy 3 does it).
    async fn invite_join(self: Arc<Self>, guild: Id<GuildMarker>, who: Member) {
        let before =
            self.invites.lock().unwrap_or_else(|p| p.into_inner()).get(&guild.get()).cloned().unwrap_or_default();
        let after = self.read_invites(guild).await;
        if let Some(a) = &after {
            self.invites.lock().unwrap_or_else(|p| p.into_inner()).insert(guild.get(), a.clone());
        }
        let mut used =
            after.as_ref().and_then(|a| gb_core::invites::used_invite(&before, a)).map(|(c, i)| (c, i, false));
        if used.is_none() {
            // the server's own custom link (discord.gg/name)
            if let Some(code) = async { self.http.guild(guild).await.ok()?.model().await.ok()?.vanity_url_code }.await {
                used = Some((code, None, true));
            }
        }
        for action in self.bot.on_invite_join(&guild.to_string(), &who, used, now_ms()) {
            self.spawn(guild, action);
        }
    }
    /// Posts a roleplay action in the channel and gives the private answer to show the member.
    async fn rp_send(
        &self,
        guild: Id<GuildMarker>,
        channel: &str,
        action: &str,
        from: &str,
        to: Option<&str>,
        gif: Option<&str>,
    ) -> Card {
        let me = self.me.to_string();
        let Some((card, ping)) = self.bot.rp_post(&guild.to_string(), action, from, to, gif, Some(&me)) else {
            return Card::new(gb_core::Area::Games).line("Pick an action from the list.").private();
        };
        match self.perform(guild, Action::Send { channel: channel.to_string(), card, ping, roles: Vec::new() }).await {
            Ok(()) => Card::new(gb_core::Area::Games).line("✅ Posted.").private(),
            Err(why) => Card::new(gb_core::Area::Games).line(format!("⚠️ {why}")).private(),
        }
    }
    /// Carries an action out on the side and notes a failure in the log.
    /// `/lockdown`: stops @everyone talking in every text channel, remembering exactly what each channel had so that
    /// opening the server again puts everything back as it was.
    async fn lockdown(&self, guild: Id<GuildMarker>, on: bool, scope: &str) -> Result<(), String> {
        use twilight_model::guild::Permissions as P;
        use twilight_model::http::permission_overwrite::{PermissionOverwrite, PermissionOverwriteType};
        let g = guild.to_string();
        let talk = P::SEND_MESSAGES
            | P::SEND_MESSAGES_IN_THREADS
            | P::ADD_REACTIONS
            | P::CREATE_PUBLIC_THREADS
            | P::CREATE_PRIVATE_THREADS;
        // voice: nobody new joins, and nobody in a call can talk, share their screen or use its text chat
        let hush = P::CONNECT
            | P::SPEAK
            | P::STREAM
            | P::SEND_MESSAGES
            | P::ADD_REACTIONS
            | P::REQUEST_TO_SPEAK
            | P::USE_SOUNDBOARD;
        use twilight_model::channel::ChannelType as T;
        let (text, voice) = (scope != "voice", scope != "text");
        let everyone = guild.cast();
        let refused = |why: String| format!("Lockdown: {why} (I need Manage Channels and Manage Roles)");
        let mut failed = 0;
        if on {
            let all = self
                .http
                .guild_channels(guild)
                .await
                .map_err(|e| refused(e.to_string()))?
                .models()
                .await
                .map_err(|e| e.to_string())?;
            let mut saved = Vec::new();
            for c in all.iter().filter(|c| {
                (text && matches!(c.kind, T::GuildText | T::GuildAnnouncement | T::GuildForum))
                    || (voice && matches!(c.kind, T::GuildVoice | T::GuildStageVoice))
            }) {
                let block = if matches!(c.kind, T::GuildVoice | T::GuildStageVoice) { hush } else { talk };
                let mine = c.permission_overwrites.as_ref().and_then(|o| {
                    o.iter().find(|o| {
                        o.id.get() == guild.get()
                            && o.kind == twilight_model::channel::permission_overwrite::PermissionOverwriteType::Role
                    })
                });
                let (allow, deny, had) =
                    mine.map(|o| (o.allow, o.deny, true)).unwrap_or((P::empty(), P::empty(), false));
                saved.push(json!({ "c": c.id.to_string(), "had": had, "allow": allow.bits(), "deny": deny.bits() }));
                let over = PermissionOverwrite {
                    allow: Some(allow & !block),
                    deny: Some(deny | block),
                    id: everyone,
                    kind: PermissionOverwriteType::Role,
                };
                if self.http.update_channel_permission(c.id, &over).reason("Lockdown").await.is_err() {
                    failed += 1;
                }
            }
            let _ = self.bot.db.get().data_set(&g, "moderation", "lockdownSaved", &json!(saved));
        } else {
            let saved = self
                .bot
                .db
                .get()
                .data_get(&g, "moderation", "lockdownSaved")
                .ok()
                .flatten()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            for s in &saved {
                let Some(c) = s["c"].as_str().and_then(|c| c.parse::<Id<ChannelMarker>>().ok()) else { continue };
                let ok = if s["had"] == true {
                    let over = PermissionOverwrite {
                        allow: Some(P::from_bits_truncate(s["allow"].as_u64().unwrap_or(0))),
                        deny: Some(P::from_bits_truncate(s["deny"].as_u64().unwrap_or(0))),
                        id: everyone,
                        kind: PermissionOverwriteType::Role,
                    };
                    self.http.update_channel_permission(c, &over).reason("Lockdown over").await.is_ok()
                } else {
                    self.http.delete_channel_permission(c).role(everyone.cast()).reason("Lockdown over").await.is_ok()
                };
                if !ok {
                    failed += 1;
                }
            }
            let _ = self.bot.db.get().data_delete(&g, "moderation", "lockdownSaved");
        }
        if failed > 0 {
            return Err(format!(
                "Lockdown: {} could not be changed (I need Manage Channels and Manage Roles there).",
                gb_core::card::count(failed as i64, "channel")
            ));
        }
        Ok(())
    }
    /// Reads the newest messages of every text channel (as many as the server keeps) and saves the ones there is no
    /// copy of yet. Gives how many were new.
    async fn read_history(&self, guild: Id<GuildMarker>) -> usize {
        use twilight_model::channel::ChannelType as T;
        let g = guild.to_string();
        let keep = self.bot.messages_keep(&g);
        if keep == 0 {
            return 0;
        }
        let Some(all) = async { self.http.guild_channels(guild).await.ok()?.models().await.ok() }.await else {
            return 0;
        };
        let mut filled = 0;
        for c in all.iter().filter(|c| matches!(c.kind, T::GuildText | T::GuildAnnouncement)) {
            let (mut before, mut got) = (None, 0i64);
            while got < keep {
                let req = self.http.channel_messages(c.id).limit(100);
                let page = match before {
                    Some(b) => req.before(b).await,
                    None => req.await,
                };
                let Some(list) = (match page {
                    Ok(p) => p.models().await.ok(),
                    Err(_) => None,
                }) else {
                    break;
                };
                if list.is_empty() {
                    break;
                }
                got += list.len() as i64;
                before = list.iter().min_by_key(|m| m.timestamp.as_micros()).map(|m| m.id);
                let saved: Vec<gb_data::backup::SavedMessage> =
                    list.iter()
                        .filter(|m| !m.author.bot)
                        .map(|m| gb_data::backup::SavedMessage {
                            id: m.id.to_string(),
                            channel: c.id.to_string(),
                            author: m.author.id.to_string(),
                            name: m
                                .member
                                .as_ref()
                                .and_then(|p| p.nick.clone())
                                .or_else(|| m.author.global_name.clone())
                                .unwrap_or_else(|| m.author.name.clone()),
                            avatar: m.author.avatar.map(|h| {
                                format!("https://cdn.discordapp.com/avatars/{}/{h}.png?size=128", m.author.id)
                            }),
                            content: m.content.clone(),
                            files: serde_json::to_string(
                                &m.attachments.iter().take(10).map(|a| a.filename.clone()).collect::<Vec<_>>(),
                            )
                            .unwrap_or_else(|_| "[]".into()),
                            at: m.timestamp.as_micros() / 1000,
                        })
                        .collect();
                filled += self.bot.messages_fill(&g, &saved);
                if list.len() < 100 {
                    break;
                }
            }
        }
        filled
    }
    /// Posts a channel's saved messages again through a webhook, under each author's name and picture, oldest first.
    /// Messages still in the channel are skipped. Gives how many were posted, and why it stopped early.
    async fn repost_saved(&self, guild: Id<GuildMarker>, channel: Id<ChannelMarker>) -> (usize, Option<String>) {
        let saved = self.bot.saved_messages(&guild.to_string(), &channel.to_string());
        if saved.is_empty() {
            return (0, None);
        }
        // what is still there (the newest 100 are enough: a wiped channel has few or none)
        let still: std::collections::HashSet<String> =
            async { self.http.channel_messages(channel).limit(100).await.ok()?.models().await.ok() }
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|m| m.id.to_string())
                .collect();
        let hook = match self.http.create_webhook(channel, "Good Boy restore").await {
            Ok(r) => match r.model().await {
                Ok(w) => w,
                Err(e) => return (0, Some(e.to_string())),
            },
            Err(e) => return (0, Some(format!("I need Manage Webhooks in that channel ({e})"))),
        };
        let Some(token) = hook.token.clone() else { return (0, Some("Discord gave no webhook token".into())) };
        let none = AllowedMentions { parse: Vec::new(), replied_user: false, roles: Vec::new(), users: Vec::new() };
        let (mut done, mut why) = (0, None);
        for m in saved.iter().filter(|m| !still.contains(&m.id)) {
            let (name, text) = gb_core::Bot::repost_text(m);
            let mut req =
                self.http.execute_webhook(hook.id, &token).username(&name).content(&text).allowed_mentions(Some(&none));
            if let Some(a) = m.avatar.as_deref() {
                req = req.avatar_url(a);
            }
            match req.await {
                Ok(_) => done += 1,
                Err(e) => {
                    why = Some(e.to_string());
                    break;
                }
            }
            // webhooks may post about 5 times every 2 seconds
            tokio::time::sleep(std::time::Duration::from_millis(450)).await;
        }
        let _ = self.http.delete_webhook(hook.id).await;
        (done, why)
    }
    /// The sound of one of the music bots: 0 is the main bot, 1 and up are helpers.
    fn voice_for(&self, slot: usize) -> &Arc<voice::Voice> {
        self.helper_voices.get(slot).and_then(|v| v.as_ref()).unwrap_or(&self.voice)
    }
    /// Counting and word chains carry on from what members posted while the bot was off: each game channel is read
    /// from the last move the bot counted (up to 500 messages), and the bot follows the game from there.
    async fn catch_up_games(self: Arc<Self>, guild: Id<GuildMarker>) {
        const MOST: usize = 500;
        let gid = guild.to_string();
        for (channel, after) in self.bot.counting_catch_up_from(&gid) {
            let (Ok(cid), Ok(mut after)) = (channel.parse::<u64>(), after.parse::<u64>()) else { continue };
            let Some(cid) = Id::<ChannelMarker>::new_checked(cid) else { continue };
            let mut missed = Vec::new();
            while missed.len() < MOST {
                let Some(from) = Id::<twilight_model::id::marker::MessageMarker>::new_checked(after) else { break };
                let Ok(page) = self.http.channel_messages(cid).after(from).limit(100).await else { break };
                let Ok(mut list) = page.models().await else { break };
                if list.is_empty() {
                    break;
                }
                list.sort_by_key(|m| m.id.get());
                after = list.last().map(|m| m.id.get()).unwrap_or(after);
                let full = list.len() == 100;
                for m in list {
                    let mut author = member_from(&m.author, m.member.as_ref(), guild);
                    author.perms = self.bot.directory.power_of(&gid, &author.id, &author.roles);
                    missed.push(MessageEvent {
                        guild: gid.clone(),
                        place: self.places.lock().unwrap_or_else(|p| p.into_inner()).place(cid),
                        author,
                        id: m.id.to_string(),
                        text: m.content.clone(),
                        mentions: m.mentions.len() + m.mention_roles.len(),
                        mentioned: Vec::new(),
                        files: Vec::new(),
                        at_ms: m.timestamp.as_micros() / 1000,
                    });
                }
                if !full {
                    break;
                }
            }
            if missed.is_empty() {
                continue;
            }
            let actions =
                self.bot.counting_catch_up(&gid, &channel, &missed, &mut |lo, hi| fastrand::i64(lo..=hi.max(lo)));
            for action in actions {
                self.spawn(guild, action);
            }
        }
    }
    fn spawn(self: &Arc<Self>, guild: Id<GuildMarker>, action: Action) {
        let link = self.clone();
        // wait, then ask the bot what to do (a sticky message's quiet moment)
        if let Action::Backfill { days, by, channel } = action {
            let link = self.clone();
            tokio::spawn(async move { link.backfill(guild, days, by, channel).await });
            return;
        }
        if let Action::Later { after_ms, note } = action {
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(after_ms)).await;
                for a in link.bot.on_later(&guild.to_string(), &note) {
                    link.spawn(guild, a);
                }
            });
            return;
        }
        tokio::spawn(async move {
            let kept = matches!(
                action,
                Action::Kick { .. } | Action::Ban { .. } | Action::Unban { .. } | Action::Timeout { .. }
            )
            .then(|| action.clone());
            if let Err(why) = link.perform(guild, action).await {
                eprintln!("Good Boy Discord action failed in server {guild}: {why}");
                // a case for something Discord refused does not stay in the history
                if let Some(kept) = kept {
                    link.bot.action_refused(&guild.to_string(), &kept);
                }
            }
        });
    }

    /// A short private note (see `brief`) is taken down after 10 seconds.
    fn dismiss_soon(&self, key: String, token: &str, followup: Option<Id<twilight_model::id::marker::MessageMarker>>) {
        self.dismiss
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(key, Dismiss { token: token.to_string(), followup, due: now_ms() + BRIEF_SECONDS * 1000 });
    }
    /// A private (only-you) message was sent: it is taken down when nobody has touched it for the server's idle time.
    /// `key` names the message (a button on the same message uses the same key, so a press starts the wait again).
    fn dismiss_later(&self, key: String, token: &str, followup: Option<Id<twilight_model::id::marker::MessageMarker>>) {
        let secs = self.bot.directory.dismiss_seconds();
        if secs == 0 {
            return;
        }
        self.dismiss
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(key, Dismiss { token: token.to_string(), followup, due: now_ms() + secs as i64 * 1000 });
    }
    /// The key of the message an interaction answers: the message a button is on, or the interaction itself.
    /// The keys a message might be waiting under: the interaction that made it (a command's own answer, or a reply a
    /// button press made), a follow-up, or an edit we started waiting on.
    fn dismiss_keys(i: &Interaction) -> Vec<String> {
        let Some(m) = i.message.as_ref() else { return Vec::new() };
        let mut keys = vec![format!("m{}", m.id), format!("f{}", m.id)];
        if let Some(meta) = m.interaction_metadata.as_ref() {
            keys.push(format!("i{}", meta.id));
        }
        keys
    }
    /// Somebody pressed something on a message that is waiting to go: its wait starts again. With `new_token` (the press
    /// edits the message) the new link, which lasts 15 minutes from now, takes over. False when it was not waiting.
    fn dismiss_refresh(&self, i: &Interaction, new_token: Option<&str>) -> bool {
        let secs = self.bot.directory.dismiss_seconds();
        if secs == 0 {
            return false;
        }
        let mut all = self.dismiss.lock().unwrap_or_else(|p| p.into_inner());
        let mut found = false;
        for key in Self::dismiss_keys(i) {
            if let Some(d) = all.get_mut(&key) {
                d.due = now_ms() + secs as i64 * 1000;
                if let Some(t) = new_token {
                    d.token = t.to_string();
                }
                found = true;
            }
        }
        found
    }
    fn touch_private(&self, i: &Interaction) {
        self.dismiss_refresh(i, None);
    }
    /// A private message was made or edited by this answer: `new_message` is false when a button press edited the
    /// message it was on (the wait carries on under the new link), true when it made a message of its own.
    fn dismiss_answer(&self, i: &Interaction, new_message: bool) {
        if !new_message {
            if self.dismiss_refresh(i, Some(&i.token)) {
                return;
            }
            if let Some(m) = i.message.as_ref() {
                return self.dismiss_later(format!("m{}", m.id), &i.token, None);
            }
        }
        self.dismiss_later(format!("i{}", i.id), &i.token, None);
    }
    /// Takes down the private messages whose time has come. Their links last 15 minutes, so none is held longer.
    async fn sweep_private(&self) {
        let due: Vec<(String, Dismiss)> = {
            let mut all = self.dismiss.lock().unwrap_or_else(|p| p.into_inner());
            let now = now_ms();
            let keys: Vec<String> = all.iter().filter(|(_, d)| d.due <= now).map(|(k, _)| k.clone()).collect();
            keys.into_iter().filter_map(|k| all.remove(&k).map(|d| (k, d))).collect()
        };
        for (_, d) in due {
            let api = self.http.interaction(self.app);
            let _ = match d.followup {
                Some(m) => api.delete_followup(&d.token, m).await.map(|_| ()),
                None => api.delete_response(&d.token).await.map(|_| ()),
            };
        }
    }
    /// Runs the bot's answer to a button press on a worker thread: games draw their pictures there, and the connection
    /// keeps going meanwhile. Discord refuses a press that is not answered within three seconds, so when the work takes
    /// longer than two, Discord is told "one moment" first and the answer follows as an edit (or a follow-up).
    async fn run_button(self: &Arc<Self>, i: &Interaction, guild: Id<GuildMarker>, ev: ButtonEvent) -> Vec<Action> {
        let me = self.clone();
        let mut work = tokio::task::spawn_blocking(move || {
            let g = guild.get();
            let names = me.names.lock().unwrap_or_else(|p| p.into_inner());
            me.guarded(guild, "a button", || {
                me.bot.on_button(
                    &ev,
                    &|id| id.parse::<u64>().ok().and_then(|u| names.0.get(&(g, u)).cloned()),
                    &mut |lo, hi| fastrand::i64(lo..=hi.max(lo)),
                )
            })
        });
        let done = match tokio::time::timeout(std::time::Duration::from_millis(2000), &mut work).await {
            Ok(done) => done,
            Err(_) => {
                let ack = InteractionResponse {
                    kind: twilight_model::http::interaction::InteractionResponseType::DeferredUpdateMessage,
                    data: None,
                };
                if self.http.interaction(self.app).create_response(i.id, &i.token, &ack).await.is_ok() {
                    self.slow.lock().unwrap_or_else(|p| p.into_inner()).insert(i.id.get());
                }
                work.await
            }
        };
        done.unwrap_or_else(|_| {
            vec![Action::Reply {
                card: Card::new(gb_core::Area::General)
                    .line("⚠️ Something went wrong with a button. It was written to the Logs page so it can be fixed.")
                    .private(),
            }]
        })
    }
    /// The bot is stopping (a restart, an update, closing the app): every private window still open is told so and then
    /// taken down, instead of being left on screen with buttons that no longer work. At most 10 seconds are spent.
    async fn close_windows_for_restart(&self) {
        let windows: Vec<Dismiss> = {
            let mut all = self.dismiss.lock().unwrap_or_else(|p| p.into_inner());
            all.drain().map(|(_, d)| d).take(200).collect()
        };
        if windows.is_empty() {
            return;
        }
        let card = Card::new(gb_core::Area::General)
            .line("🔄 Good Boy is restarting. This window is closing; open it again in a minute.");
        let Ok(parts) = components(&card) else { return };
        let work = async {
            let api = self.http.interaction(self.app);
            for d in &windows {
                let _ = match d.followup {
                    Some(m) => api.update_followup(&d.token, m).components(Some(&parts)).await.map(|_| ()),
                    None => api
                        .update_response(&d.token)
                        .flags(MessageFlags::IS_COMPONENTS_V2)
                        .components(Some(&parts))
                        .await
                        .map(|_| ()),
                };
            }
            // long enough to read the notice
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            for d in &windows {
                let _ = match d.followup {
                    Some(m) => api.delete_followup(&d.token, m).await.map(|_| ()),
                    None => api.delete_response(&d.token).await.map(|_| ()),
                };
            }
        };
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), work).await;
    }
    /// The Close button on a private window: acknowledge the press, then delete the message it was on.
    async fn close_window(&self, i: &Interaction) {
        let api = self.http.interaction(self.app);
        let ack = InteractionResponse {
            kind: twilight_model::http::interaction::InteractionResponseType::DeferredUpdateMessage,
            data: None,
        };
        if api.create_response(i.id, &i.token, &ack).await.is_ok() {
            let _ = api.delete_response(&i.token).await;
        }
        let mut all = self.dismiss.lock().unwrap_or_else(|p| p.into_inner());
        for key in Self::dismiss_keys(i) {
            all.remove(&key);
        }
    }
    /// Whether this interaction was already acknowledged because it was slow (taking the mark off, so it counts once).
    fn take_slow(&self, i: &Interaction) -> bool {
        self.slow.lock().unwrap_or_else(|p| p.into_inner()).remove(&i.id.get())
    }
    /// Runs the bot's answer to one interaction. If it panics, the person still gets an answer (instead of "the application did
    /// not respond"), and what went wrong goes to the Logs page so it can be found and fixed.
    fn guarded(&self, guild: Id<GuildMarker>, what: &str, run: impl FnOnce() -> Vec<Action>) -> Vec<Action> {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
            Ok(out) => out,
            Err(payload) => {
                let why = payload
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "something unexpected".into());
                self.problem(Some(guild), &format!("{what} crashed: {why}"));
                vec![Action::Reply {
                    card: Card::new(gb_core::Area::General)
                        .line(format!(
                            "⚠️ Something went wrong with {what}. It was written to the Logs page so it can be fixed."
                        ))
                        .private(),
                }]
            }
        }
    }
    /// A problem worth seeing: printed, and shown on the Logs page.
    fn problem(&self, guild: Option<Id<GuildMarker>>, text: &str) {
        eprintln!("{text}");
        if let Some(g) = guild {
            self.bot.db.seen().note(&g.to_string(), "error", &text.chars().take(300).collect::<String>());
        }
    }
    async fn answer(&self, interaction: &Interaction, card: &Card, update: bool) {
        // a card with a picture: the picture is sent instead, with the card's buttons (the card is the fallback)
        if !update {
            if let Some(gb_core::Art::Rank(art)) = &card.art {
                return self.answer_rank_picture(interaction, art, card).await;
            }
            if let Some(gb_core::Art::Family(art)) = &card.art {
                return self.answer_family_picture(interaction, art, card).await;
            }
        }
        let shown = with_close(card);
        let card = &shown;
        let parts = match components(card) {
            Ok(p) => p,
            Err(e) => {
                self.problem(
                    interaction.guild_id,
                    &format!("A reply was not sent ({e}) - the card is too big or has a part Discord refuses"),
                );
                let fallback = Card::new(gb_core::Area::General)
                    .line("⚠️ That screen could not be shown (it was written to the Logs page).")
                    .private();
                if let Ok(p) = components(&fallback) {
                    if let Ok(r) = serde_json::from_value::<InteractionResponse>(
                        json!({ "type": 4, "data": { "flags": flags(&fallback).bits(), "components": p } }),
                    ) {
                        let _ = self
                            .http
                            .interaction(self.app)
                            .create_response(interaction.id, &interaction.token, &r)
                            .await;
                    }
                }
                return;
            }
        };
        if self.take_slow(interaction) {
            // already acknowledged: an edit of the message that was pressed, or a new message sent as a follow-up
            let (files, quiet) = (files_of(card), AllowedMentions::default());
            let api = self.http.interaction(self.app);
            let sent = if update {
                api.update_response(&interaction.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .attachments(&files)
                    .allowed_mentions(Some(&quiet))
                    .await
                    .map(|_| ())
            } else {
                let sent = api
                    .create_followup(&interaction.token)
                    .flags(flags(card))
                    .components(&parts)
                    .attachments(&files)
                    .allowed_mentions(Some(&quiet))
                    .await;
                match sent {
                    Ok(r) => {
                        if brief(card) {
                            if let Ok(m) = r.model().await {
                                self.dismiss_soon(format!("f{}", m.id), &interaction.token, Some(m.id));
                            }
                        }
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            };
            if let Err(e) = sent {
                self.problem(interaction.guild_id, &format!("Could not send a slow answer: {e}"));
            }
            return;
        }
        let mut response: InteractionResponse = match serde_json::from_value(
            json!({ "type": if update { 7 } else { 4 }, "data": { "flags": flags(card).bits(), "components": parts, "allowed_mentions": { "parse": [], "users": card.ping } } }),
        ) {
            Ok(r) => r,
            Err(e) => return eprintln!("A reply could not be built: {e}"),
        };
        if !card.files.is_empty() {
            if let Some(d) = response.data.as_mut() {
                d.attachments = Some(files_of(card));
            }
        }
        if let Err(e) =
            self.http.interaction(self.app).create_response(interaction.id, &interaction.token, &response).await
        {
            self.problem(interaction.guild_id, &format!("Could not answer a command: {e}"));
        } else if brief(card) && !update {
            self.dismiss_soon(format!("i{}", interaction.id), &interaction.token, None);
        } else if card.private && !keeps_files(card) {
            self.dismiss_answer(interaction, !update);
        }
    }

    /// Draws a welcome or goodbye picture: the server's background, the member's profile picture and two lines of words.
    async fn draw_greeting(&self, art: &gb_core::GreetingArt) -> Option<Vec<u8>> {
        let avatar = match &art.avatar_url {
            Some(url) => {
                let r = tokio::time::timeout(std::time::Duration::from_secs(6), self.web.get(url).send())
                    .await
                    .ok()?
                    .ok()
                    .filter(|r| r.status().is_success());
                match r {
                    Some(r) => tokio::time::timeout(std::time::Duration::from_secs(8), r.bytes())
                        .await
                        .ok()
                        .and_then(|b| b.ok())
                        .filter(|b| b.len() <= 8 << 20)
                        .map(|b| b.to_vec()),
                    None => None,
                }
            }
            None => None,
        };
        let a = art.clone();
        tokio::task::spawn_blocking(move || {
            let g = gb_art::Greeting {
                name: &a.name,
                avatar: avatar.as_deref(),
                background: a.background.as_deref(),
                title: &a.title,
                line: &a.line,
                accent: a.accent.as_deref(),
                theme: a.theme.as_deref(),
                pixel: a.pixel,
            };
            gb_art::greeting_card(&g)
        })
        .await
        .ok()
        .flatten()
    }
    /// Draws each card's banner and puts it on top of the card (the words it says are then left off). The member's
    /// picture is fetched within `wait_ms`; without it the banner shows their initials. If drawing fails, the card's
    /// own words stay.
    async fn draw_banners(&self, actions: &mut [Action], wait_ms: u64) {
        for a in actions.iter_mut() {
            let Some(card) = a.card_mut() else { continue };
            let Some(gb_core::Art::Banner(art)) = card.art.clone() else { continue };
            card.art = None;
            let avatar = match &art.avatar_url {
                Some(url) => {
                    let fetch = async {
                        let r = self.web.get(url).send().await.ok().filter(|r| r.status().is_success())?;
                        let b = r.bytes().await.ok()?;
                        (b.len() <= 8 << 20).then(|| b.to_vec())
                    };
                    tokio::time::timeout(std::time::Duration::from_millis(wait_ms), fetch).await.ok().flatten()
                }
                None => None,
            };
            let accent = card.accent.map(|c| format!("#{c:06x}"));
            let a2 = art.clone();
            let drawn = tokio::task::spawn_blocking(move || {
                let stats: Vec<(&str, &str)> = a2.stats.iter().map(|(l, v)| (l.as_str(), v.as_str())).collect();
                gb_art::banner(&gb_art::Banner {
                    kicker: &a2.kicker,
                    title: &a2.title,
                    sub: &a2.sub,
                    avatar: avatar.as_deref(),
                    icon: a2.icon.as_deref(),
                    badge: a2.badge.as_ref().map(|(l, v)| (l.as_str(), v.as_str())),
                    round: a2.round,
                    stats: &stats,
                    accent: accent.as_deref(),
                })
            })
            .await
            .ok()
            .flatten();
            if let Some(png) = drawn {
                if !art.keep.is_empty() {
                    card.title = None;
                    card.lines = art.keep.clone();
                    card.picture = None;
                    card.bar = None;
                }
                card.files.insert(0, gb_core::CardFile { name: gb_core::card::BANNER_FILE.into(), data: png.into() });
            }
        }
    }
    /// Draws a rank card (the member's own theme, colors and background; a moving profile picture gives a moving card).
    async fn draw_rank(&self, guild: &str, art: &gb_core::RankArt) -> Option<(&'static str, Vec<u8>)> {
        let guild = guild.to_string();
        let fetch = |url: Option<String>, most: usize| {
            let web = self.web.clone();
            let bot = self.bot.clone();
            let guild = guild.clone();
            async move {
                let url = url?;
                // a background the member uploaded is kept on this computer
                if url.starts_with("file:") {
                    let bytes = std::fs::read(bot.rank_background_path(&guild, &url)?).ok()?;
                    return (bytes.len() <= most).then_some(bytes);
                }
                let r =
                    tokio::time::timeout(std::time::Duration::from_secs(6), web.get(&url).send()).await.ok()?.ok()?;
                if !r.status().is_success() {
                    return None;
                }
                let b = tokio::time::timeout(std::time::Duration::from_secs(8), r.bytes()).await.ok()?.ok()?;
                (b.len() <= most).then(|| b.to_vec())
            }
        };
        // an animated profile picture has a hash that starts with a_: its moving version is the .gif
        let moving = art.avatar_url.as_deref().filter(|u| u.contains("/a_")).map(|u| u.replacen(".png", ".gif", 1));
        let (gif, still, background) = tokio::join!(
            fetch(moving, 6 << 20),
            fetch(art.avatar_url.clone(), 8 << 20),
            fetch(art.background.clone(), 8 << 20)
        );
        let a = art.clone();
        tokio::task::spawn_blocking(move || {
            let r = gb_art::Rank {
                name: &a.name,
                avatar: still.as_deref(),
                level: a.level,
                into: a.into,
                needed: a.needed,
                rank: a.rank,
                xp: a.xp,
                messages: a.messages,
                accent: a.accent.as_deref(),
                accent2: a.accent2.as_deref(),
                theme: a.theme.as_deref(),
                background: background.as_deref(),
                pixel: a.pixel,
                prestige: a.prestige,
            };
            if let Some(g) = gif.as_deref() {
                if let Some(moving) = gb_art::rank_card_animated(&r, g) {
                    return Some(("rank.gif", moving));
                }
            }
            gb_art::rank_card(&r).map(|png| ("rank.png", png))
        })
        .await
        .ok()
        .flatten()
    }
    /// Draws a rank card (Good Boy 3's picture) and sends it with the card's buttons. The answer is "thinking…" first, so
    /// the pictures can take the time they need (a cold connection to Discord's picture server is slower than the three
    /// seconds an answer is allowed). A member with a moving profile picture gets a moving card. When the card cannot
    /// be drawn, the text version is sent instead.
    async fn answer_rank_picture(&self, interaction: &Interaction, art: &gb_core::RankArt, card: &Card) {
        let defer = InteractionResponse {
            kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
            data: None,
        };
        if self.http.interaction(self.app).create_response(interaction.id, &interaction.token, &defer).await.is_err() {
            return;
        }
        let drawn = self.draw_rank(&interaction.guild_id.map(|g| g.to_string()).unwrap_or_default(), art).await;
        let quiet = AllowedMentions::default();
        let Some((name, bytes)) = drawn else {
            // the text version
            let mut text = card.clone();
            text.art = None;
            if let Ok(parts) = components(&text) {
                if let Err(e) = self
                    .http
                    .interaction(self.app)
                    .update_response(&interaction.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .allowed_mentions(Some(&quiet))
                    .await
                {
                    eprintln!("Could not send the rank card: {e}");
                }
            }
            return;
        };
        let buttons: Vec<serde_json::Value> = card
            .buttons
            .iter()
            .map(|b| {
                let mut x = json!({ "type": 2, "style": 2, "custom_id": b.id, "label": b.label });
                if let Some(e) = &b.emoji {
                    x["emoji"] = json!({ "name": e });
                }
                x
            })
            .collect();
        let rows = if buttons.is_empty() { json!([]) } else { json!([{ "type": 1, "components": buttons }]) };
        let parts = serde_json::from_value::<Vec<Component>>(rows).unwrap_or_default();
        let file = twilight_model::http::attachment::Attachment::from_bytes(name.into(), bytes, 0);
        if let Err(e) = self
            .http
            .interaction(self.app)
            .update_response(&interaction.token)
            .components(Some(&parts))
            .attachments(&[file])
            .allowed_mentions(Some(&quiet))
            .await
        {
            eprintln!("Could not send the rank card: {e}");
        }
    }
    /// Counts older messages from channel history (Good Boy 3's backfill) and messages whoever asked when done.
    /// Messages already counted live are left out; bots and opted-out members are not counted.
    async fn backfill(self: &Arc<Self>, guild: Id<GuildMarker>, days: Option<i64>, by: String, channel: String) {
        let g = guild.to_string();
        let (off, cutoff, optout, ignored) = self.bot.counting_rules(&g);
        let since = days.map(|d| now_ms() - d * 86_400_000).unwrap_or(0);
        let mut users: HashMap<(String, String), i64> = HashMap::new();
        let mut chans: HashMap<(String, String), i64> = HashMap::new();
        let mut hours: HashMap<i64, i64> = HashMap::new();
        let (mut total, mut counted_channels, mut oldest) = (0i64, 0i64, None::<i64>);
        let (mut skipped, mut truncated): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        let channels: Vec<String> = self
            .bot
            .directory
            .channels(&g)
            .into_iter()
            .filter(|c| c.kind == "text" && !ignored.contains(&c.id))
            .map(|c| c.id)
            .collect();
        for cid in channels {
            let Ok(c) = cid.parse::<Id<ChannelMarker>>() else { continue };
            let (mut before, mut got, mut readable, mut hit_old) = (None, 0i64, true, false);
            loop {
                let req = self.http.channel_messages(c).limit(100);
                let page = match before {
                    Some(b) => req.before(b).await,
                    None => req.await,
                };
                let Ok(page) = page else {
                    readable = false;
                    break;
                };
                let Ok(list) = page.models().await else {
                    readable = false;
                    break;
                };
                if list.is_empty() {
                    break;
                }
                before = list.iter().min_by_key(|m| m.timestamp.as_micros()).map(|m| m.id);
                for m in &list {
                    let at = m.timestamp.as_micros() / 1000;
                    if at < since {
                        hit_old = true;
                        continue;
                    }
                    if at >= cutoff {
                        continue;
                    }
                    got += 1;
                    if !m.author.bot && !optout.contains(&m.author.id.to_string()) {
                        let day = gb_core::stats::day_key(at, off);
                        *users.entry((m.author.id.to_string(), day.clone())).or_default() += 1;
                        *chans.entry((cid.clone(), day)).or_default() += 1;
                        *hours.entry(((at + off * 3_600_000).div_euclid(3_600_000)).rem_euclid(24)).or_default() += 1;
                        total += 1;
                        oldest = Some(oldest.map_or(at, |o| o.min(at)));
                    }
                }
                if hit_old || list.len() < 100 {
                    break;
                }
            }
            if !readable && got == 0 {
                skipped.push(cid);
                continue;
            }
            counted_channels += 1;
        }
        let _ = &mut truncated;
        let result = json!({ "ranAt": now_ms(), "days": days, "messages": total, "channels": counted_channels, "skipped": skipped, "truncated": truncated, "oldest": oldest });
        self.bot.backfilled(
            &g,
            result,
            &users.into_iter().map(|((u, d), n)| (u, d, n)).collect::<Vec<_>>(),
            &chans.into_iter().map(|((c, d), n)| (c, d, n)).collect::<Vec<_>>(),
            &hours.into_iter().collect::<Vec<_>>(),
        );
        let span = days.map(|d| format!("the last {d} days")).unwrap_or_else(|| "all time".into());
        let card = Card::new(gb_core::Area::General).line(format!("✅ **Message history counted** ({span}): {total} messages in {counted_channels} channels. Run `/stats coverage` to see exactly what the numbers include."));
        match by.parse::<Id<UserMarker>>() {
            Ok(u) if self.dm(u, &card).await.is_ok() => {}
            _ => {
                if let Ok(c) = channel.parse::<Id<ChannelMarker>>() {
                    if let Ok(parts) = components(&card) {
                        let _ = self.http.create_message(c).flags(flags(&card)).components(&parts).await;
                    }
                }
            }
        }
    }
    /// Everyone in the server, as the inactive-members tools need to see them.
    /// Every member on a server's public MEE6 leaderboard, a page of 1,000 at a time (a second apart, as MEE6 asks).
    async fn mee6_levels(&self, guild: &str) -> Result<Vec<gb_core::levelimport::Row>, String> {
        use gb_core::levelimport as li;
        let mut all = Vec::new();
        for page in 0..li::MEE6_PAGES {
            if page > 0 {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
            let text = feeds::text(&self.web, &li::mee6_url(guild, page), 5_000_000).await.map_err(|why| {
                if why.contains("401") || why.contains("403") || why.contains("404") { "MEE6 would not share this server's levels. On MEE6's dashboard, open Leaderboard and make it public, then try again.".to_string() } else { format!("MEE6 could not be read: {why}") }
            })?;
            let rows = li::parse(&text)?;
            if rows.is_empty() {
                break;
            }
            all.extend(rows);
            if all.len() >= li::MOST_ROWS {
                break;
            }
        }
        Ok(all)
    }
    async fn member_facts(&self, guild: Id<GuildMarker>) -> Vec<gb_core::stats::MemberFact> {
        let dir = &self.bot.directory;
        let g = guild.to_string();
        let (mut out, mut after) = (Vec::new(), None);
        loop {
            let req = self.http.guild_members(guild).limit(1000);
            let Ok(page) = (match after {
                Some(a) => req.after(a).await,
                None => req.await,
            }) else {
                break;
            };
            let Ok(list) = page.models().await else { break };
            for m in &list {
                let roles: Vec<String> = m.roles.iter().map(|r| r.to_string()).collect();
                let perms = dir.power_of(&g, &m.user.id.to_string(), &roles);
                let top = roles.iter().filter_map(|r| dir.role(&g, r)).map(|r| r.position).max().unwrap_or(0);
                out.push(gb_core::stats::MemberFact {
                    id: m.user.id.to_string(),
                    name: m.nick.clone().or_else(|| m.user.global_name.clone()).unwrap_or_else(|| m.user.name.clone()),
                    bot: m.user.bot,
                    joined_at: m.joined_at.map(|t| t.as_micros() / 1000),
                    perms,
                    roles,
                    owner: false,
                    kickable: dir.my_top(&g).is_some_and(|t| t > top) && perms & (1 << 3) == 0,
                });
            }
            after = list.last().map(|m| m.user.id);
            if list.len() < 1000 {
                break;
            }
        }
        out
    }
    async fn dm(&self, user: Id<UserMarker>, card: &Card) -> Result<(), String> {
        let ch = self
            .http
            .create_private_channel(user)
            .await
            .map_err(|_| "no DM".to_string())?
            .model()
            .await
            .map_err(|e| e.to_string())?;
        let parts = components(card).map_err(|e| e.to_string())?;
        self.http.create_message(ch.id).flags(flags(card)).components(&parts).await.map_err(|_| "no DM".to_string())?;
        Ok(())
    }
    /// Counter channels: renamed to their numbers, only when the name changed.
    async fn refresh_counters(&self, guild: Id<GuildMarker>, items: &[(String, String)]) {
        let dir = &self.bot.directory;
        let g = guild.to_string();
        let mut v: HashMap<&str, i64> = HashMap::new();
        let counts = match self.http.guild(guild).with_counts(true).await {
            Ok(r) => r.model().await.ok(),
            Err(_) => None,
        };
        let total = counts
            .as_ref()
            .and_then(|c| c.approximate_member_count)
            .map(|n| n as i64)
            .or_else(|| dir.members(&g).map(|n| n as i64))
            .unwrap_or(0);
        let need_bots = items.iter().any(|(_, t)| t.contains("{bots}") || t.contains("{humans}"));
        let bots = if need_bots { self.member_facts(guild).await.iter().filter(|m| m.bot).count() as i64 } else { 0 };
        let voice: i64 =
            dir.channels(&g).iter().filter(|c| c.kind == "voice").map(|c| dir.in_voice(&g, &c.id).len() as i64).sum();
        v.insert("members", total);
        v.insert("bots", bots);
        v.insert("humans", (total - bots).max(0));
        v.insert("online", counts.as_ref().and_then(|c| c.approximate_presence_count).map(|n| n as i64).unwrap_or(0));
        v.insert("boosts", counts.as_ref().and_then(|c| c.premium_subscription_count).unwrap_or(0) as i64);
        v.insert("voice", voice);
        for (channel, tpl) in items {
            let name = gb_core::stats::counter_name(tpl, &v);
            let Ok(c) = channel.parse::<Id<ChannelMarker>>() else { continue };
            if dir.channels(&g).iter().find(|x| x.id == *channel).is_some_and(|x| x.name == name) {
                continue;
            }
            if self.http.update_channel(c).name(&name).await.is_ok() {
                dir.put_channel(
                    &g,
                    gb_core::bot::Named { id: channel.clone(), name, kind: "voice", parent: String::new() },
                );
            }
        }
    }
    /// The family tree (Good Boy 3's picture): "thinking…" first, the members' avatars fetched, then the picture in
    /// the card. When it can't be drawn, the card's text tree is sent instead.
    async fn answer_family_picture(&self, interaction: &Interaction, art: &gb_core::family::FamilyArt, card: &Card) {
        let defer = InteractionResponse {
            kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
            data: None,
        };
        if self.http.interaction(self.app).create_response(interaction.id, &interaction.token, &defer).await.is_err() {
            return;
        }
        let guild = interaction.guild_id;
        let fetch = |id: String, name: String| async move {
            let user = id.parse::<Id<UserMarker>>().ok();
            let hash = match (guild, user) {
                (Some(g), Some(u)) => match self.http.guild_member(g, u).await {
                    Ok(r) => r.model().await.ok().and_then(|m| m.user.avatar),
                    Err(_) => None,
                },
                _ => None,
            };
            let bytes = match hash {
                Some(h) => {
                    async {
                        let r = self
                            .web
                            .get(format!("https://cdn.discordapp.com/avatars/{id}/{h}.png?size=64"))
                            .send()
                            .await
                            .ok()?;
                        if !r.status().is_success() {
                            return None;
                        }
                        r.bytes().await.ok().map(|b| b.to_vec()).filter(|b| b.len() <= 2 << 20)
                    }
                    .await
                }
                None => None,
            };
            (id, (name, bytes))
        };
        let mut people: HashMap<String, (String, Option<Vec<u8>>)> =
            art.names.iter().map(|(id, n)| (id.clone(), (n.clone(), None))).collect();
        // pictures that take longer than a few seconds are left out (initials instead)
        if let Ok(found) = tokio::time::timeout(
            std::time::Duration::from_secs(6),
            futures_util::future::join_all(art.names.iter().map(|(id, n)| fetch(id.clone(), n.clone()))),
        )
        .await
        {
            people.extend(found);
        }
        let a = art.clone();
        let drawn = tokio::task::spawn_blocking(move || {
            gb_art::family_tree(&a.tree, &people, Some(&a.highlight), &a.title, a.pixel)
        })
        .await
        .ok()
        .flatten();
        let mut shown = card.clone();
        shown.art = None;
        if let Some(png) = drawn {
            shown.lines.retain(|l| *l != art.text);
            shown = shown.file("family.png", png);
        }
        let Ok(parts) = components(&shown) else { return };
        let (files, quiet) = (files_of(&shown), AllowedMentions::default());
        if let Err(e) = self
            .http
            .interaction(self.app)
            .update_response(&interaction.token)
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .components(Some(&parts))
            .attachments(&files)
            .allowed_mentions(Some(&quiet))
            .await
        {
            eprintln!("Could not send the family tree: {e}");
        }
    }
    /// Good Boy 3's image quote: reads the message, draws it (moving when it can), and answers with it here, or posts
    /// it in the quote channel and tells the member where. Anything that goes wrong with a GIF falls back to the still.
    async fn answer_quote(&self, i: &Interaction, q: &gb_core::quotes::QuoteAsk) {
        let quiet = q.post_in.is_some();
        let defer = InteractionResponse {
            kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
            data: Some(twilight_model::http::interaction::InteractionResponseData {
                flags: quiet.then_some(MessageFlags::EPHEMERAL),
                ..Default::default()
            }),
        };
        if self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await.is_err() {
            return;
        }
        let say = |text: String| async move {
            let card = Card::new(gb_core::Area::General).line(text);
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&i.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
        };
        let (Ok(c), Ok(m), Some(guild)) = (
            q.channel.parse::<Id<ChannelMarker>>(),
            q.message.parse::<Id<twilight_model::id::marker::MessageMarker>>(),
            i.guild_id,
        ) else {
            return say("I couldn't find that message.".into()).await;
        };
        if q.check_sees {
            let Ok(by) = q.by.parse::<Id<UserMarker>>() else { return };
            if !can_see(self, guild, by, c).await {
                return say("You can't see that channel, so I can't quote from it.".into()).await;
            }
        }
        let Some(msg) = async { self.http.message(c, m).await.ok()?.model().await.ok() }.await else {
            return say("I couldn't find that message (check the link, and that I can read that channel).".into())
                .await;
        };
        // people may not quote themselves (unless the server allows it)
        if !q.may_quote(&msg.author.id.get().to_string()) {
            return say(
                "You can't quote your own message. Ask someone else to quote it, or quote someone else's.".into()
            )
            .await;
        }
        // mentions read as names, as Discord shows them
        let mut text = msg.content.clone();
        for u in &msg.mentions {
            let name = u.member.as_ref().and_then(|p| p.nick.clone()).unwrap_or_else(|| u.name.clone());
            text = text
                .replace(&format!("<@{}>", u.id), &format!("@{name}"))
                .replace(&format!("<@!{}>", u.id), &format!("@{name}"));
        }
        let text: String = text.trim().chars().take(420).collect();
        if text.is_empty() {
            let reads = self.bot.directory.reads_messages();
            return say(if reads { "That message has no text to quote.".into() } else { "I can't read message text yet. Turn on **Message Content Intent** in the Developer Portal (Bot > Privileged Gateway Intents) and restart me.".into() }).await;
        }
        let name = self
            .names
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .0
            .get(&(guild.get(), msg.author.id.get()))
            .cloned()
            .or_else(|| msg.author.global_name.clone())
            .unwrap_or_else(|| msg.author.name.clone());
        let fetch = |url: String, max: usize| async move {
            let r =
                tokio::time::timeout(std::time::Duration::from_secs(15), self.web.get(&url).send()).await.ok()?.ok()?;
            if !r.status().is_success() {
                return None;
            }
            r.bytes().await.ok().map(|b| b.to_vec()).filter(|b| b.len() <= max)
        };
        // the first picture in the message goes on the card (a still: an animated one shows its first frame)
        let photo = match msg.attachments.iter().find(|a| {
            a.content_type
                .as_deref()
                .is_some_and(|t| matches!(t, "image/png" | "image/jpeg" | "image/webp" | "image/gif"))
                && a.size <= 8 << 20
        }) {
            Some(a) => fetch(a.url.clone(), 8 << 20).await,
            None => None,
        };
        // the look: the pixel quote, a ready-made classic one, or the server's own colors (needs a licence)
        let look = match q.style.as_str() {
            "pixel" => None,
            "custom" => q
                .custom
                .as_ref()
                .and_then(|c| gb_art::quote::make_look(&c[0], &c[1], &c[2], gb_art::quote::Font::from_id(&c[3])))
                .or_else(|| gb_art::quote::preset_look("classic")),
            id => gb_art::quote::preset_look(id).or_else(|| gb_art::quote::preset_look("classic")),
        };
        let quote = gb_art::Quote {
            text: text.clone(),
            name,
            handle: msg.author.name.clone(),
            when: gb_core::quotes::when(msg.timestamp.as_micros() / 1000),
            color: q.color,
            pixel: q.pixel,
            picture: photo,
            look,
        };
        // one moving quote is drawn at a time: it is the heaviest thing the bot does
        static DRAWING: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
        let mut drawn: Option<(Vec<u8>, bool)> = None;
        let hash = msg.author.avatar.map(|h| h.to_string());
        if let (true, Some(h)) = (q.animated, hash.as_ref().filter(|h| h.starts_with("a_"))) {
            let mut gif = None;
            for size in [512, 256] {
                if let Some(b) =
                    fetch(format!("https://cdn.discordapp.com/avatars/{}/{h}.gif?size={size}", msg.author.id), 6 << 20)
                        .await
                {
                    gif = Some(b);
                    break;
                }
            }
            if let Some(g) = gif.filter(|g| g.starts_with(b"GIF8")) {
                let _turn = DRAWING.get_or_init(Default::default).lock().await;
                let qq = quote.clone();
                if let Ok(Some(out)) = tokio::task::spawn_blocking(move || gb_art::quote_animated(&qq, &g)).await {
                    if out.len() <= gb_art::quote::MAX_UPLOAD {
                        drawn = Some((out, true));
                    }
                }
            }
        }
        let avatar = match &hash {
            Some(h) => {
                fetch(format!("https://cdn.discordapp.com/avatars/{}/{h}.png?size=512", msg.author.id), 8 << 20).await
            }
            None => None,
        };
        if drawn.is_none() && q.motion {
            let _turn = DRAWING.get_or_init(Default::default).lock().await;
            let (qq, a) = (quote.clone(), avatar.clone());
            if let Ok(Some(out)) = tokio::task::spawn_blocking(move || gb_art::quote_motion(&qq, a.as_deref())).await {
                if out.len() <= gb_art::quote::MAX_UPLOAD {
                    drawn = Some((out, true));
                }
            }
        }
        if drawn.is_none() {
            let (qq, a) = (quote.clone(), avatar.clone());
            drawn = tokio::task::spawn_blocking(move || gb_art::quote_png(&qq, a.as_deref()))
                .await
                .ok()
                .flatten()
                .map(|p| (p, false));
        }
        let Some((bytes, moving)) = drawn else { return say("I couldn't draw that image.".into()).await };
        let file_name = if moving { "quote.gif" } else { "quote.png" };
        let mut file = twilight_model::http::attachment::Attachment::from_bytes(file_name.into(), bytes, 0);
        file.description = Some(format!("Quote by {}: {text}", msg.author.name).chars().take(900).collect());
        let url = format!("https://discord.com/channels/{guild}/{c}/{m}");
        let quiet_mentions = AllowedMentions::default();
        if let Some(target) = q.post_in.as_ref().and_then(|t| t.parse::<Id<ChannelMarker>>().ok()) {
            let posted = self
                .http
                .create_message(target)
                .content(&format!("Quoted by <@{}> · [original message]({url})", q.by))
                .attachments(std::slice::from_ref(&file))
                .allowed_mentions(Some(&quiet_mentions))
                .await;
            match posted {
                Ok(r) => {
                    if let Ok(p) = r.model().await {
                        return say(format!(
                            "Posted in <#{target}>: https://discord.com/channels/{guild}/{target}/{}",
                            p.id
                        ))
                        .await;
                    }
                }
                Err(e) => {
                    let _ = self
                        .http
                        .interaction(self.app)
                        .update_response(&i.token)
                        .content(Some(&format!(
                            "I couldn't post the quote in <#{target}> ({}). Here it is privately instead.",
                            post_refusal(target, &e)
                        )))
                        .attachments(&[file])
                        .await;
                    return;
                }
            }
            return;
        }
        if let Err(e) = self
            .http
            .interaction(self.app)
            .update_response(&i.token)
            .attachments(&[file])
            .allowed_mentions(Some(&quiet_mentions))
            .await
        {
            eprintln!("Could not send the quote: {e}");
        }
    }
    /// Deletes messages newest first, as Good Boy 3's runPurge: young ones in bulk, ones older than 14 days one by one.
    /// Gives (deleted, stopped early).
    async fn run_purge(
        &self,
        channel: &str,
        count: u64,
        from: Option<&str>,
        keep_pinned: bool,
        progress: &(dyn Fn(u64) + Sync),
    ) -> (u64, bool) {
        let Ok(c) = channel.parse::<Id<ChannelMarker>>() else { return (0, false) };
        let job = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.purges.lock().unwrap_or_else(|p| p.into_inner()).insert(channel.to_string(), job.clone());
        let stopped = || job.load(std::sync::atomic::Ordering::Relaxed);
        let (mut before, mut deleted) = (None, 0u64);
        let young_after = now_ms() - 14 * 86_400_000 + 60_000;
        while deleted < count && !stopped() {
            let req = self.http.channel_messages(c).limit(100);
            let page = match before {
                Some(b) => req.before(b).await,
                None => req.await,
            };
            let Ok(page) = page else { break };
            let Ok(list) = page.models().await else { break };
            if list.is_empty() {
                break;
            }
            before = list.iter().min_by_key(|m| m.timestamp.as_micros()).map(|m| m.id);
            let pick: Vec<&twilight_model::channel::Message> = list
                .iter()
                .filter(|m| from.is_none_or(|u| m.author.id.to_string() == u) && !(keep_pinned && m.pinned))
                .take((count - deleted) as usize)
                .collect();
            let (young, old): (Vec<_>, Vec<_>) =
                pick.into_iter().partition(|m| m.timestamp.as_micros() / 1000 > young_after);
            match young.as_slice() {
                [] => {}
                [one] => {
                    self.bot.deleting(&one.id.to_string());
                    if self.http.delete_message(c, one.id).await.is_ok() {
                        deleted += 1;
                    }
                }
                many => {
                    let ids: Vec<_> = many.iter().map(|m| m.id).collect();
                    for m in &ids {
                        self.bot.deleting(&m.to_string());
                    }
                    if self.http.delete_messages(c, &ids).await.is_ok() {
                        deleted += ids.len() as u64;
                    }
                }
            }
            for m in old {
                if stopped() {
                    break;
                }
                self.bot.deleting(&m.id.to_string());
                if self.http.delete_message(c, m.id).await.is_ok() {
                    deleted += 1;
                }
                progress(deleted);
            }
            progress(deleted);
            if list.len() < 100 {
                break;
            }
        }
        self.purges.lock().unwrap_or_else(|p| p.into_inner()).remove(channel);
        (deleted, stopped())
    }
    /// A ticket's messages (up to 1,000, oldest first) as a transcript file, in the server's format.
    async fn transcript(&self, channel: &str, head: &gb_core::TranscriptHead) -> Option<(String, Vec<u8>)> {
        let c = channel.parse::<Id<ChannelMarker>>().ok()?;
        let mut msgs: Vec<twilight_model::channel::Message> = Vec::new();
        let mut before = None;
        for _ in 0..10 {
            let req = self.http.channel_messages(c).limit(100);
            let batch = match before {
                Some(b) => req.before(b).await.ok()?.models().await.ok()?,
                None => req.await.ok()?.models().await.ok()?,
            };
            let n = batch.len();
            before = batch.last().map(|m| m.id);
            msgs.extend(batch);
            if n < 100 {
                break;
            }
        }
        msgs.reverse();
        let lines: Vec<gb_core::tickets::TranscriptMsg> = msgs
            .iter()
            .map(|m| gb_core::tickets::TranscriptMsg {
                at_ms: m.timestamp.as_micros() / 1000,
                author_tag: m.author.name.clone(),
                avatar: m
                    .author
                    .avatar
                    .map(|h| format!("https://cdn.discordapp.com/avatars/{}/{h}.png?size=64", m.author.id)),
                content: m.content.clone(),
                files: m.attachments.iter().map(|a| (a.filename.clone(), a.url.clone())).collect(),
                boxes: card_texts(&m.components)
                    .into_iter()
                    .chain(
                        m.embeds
                            .iter()
                            .map(|e| {
                                [e.title.clone(), e.description.clone()]
                                    .into_iter()
                                    .flatten()
                                    .chain(e.fields.iter().map(|f| format!("{}: {}", f.name, f.value)))
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                            .filter(|t| !t.is_empty()),
                    )
                    .collect(),
            })
            .collect();
        // pictures go inside an HTML transcript, so they can still be seen once Discord's links run out (up to 7 MB
        // of them, so the file stays under what a bot may upload)
        let mut lines = lines;
        if head.format == "html" {
            let mut budget: usize = 7 << 20;
            for line in lines.iter_mut() {
                for (name, url) in line.files.iter_mut() {
                    if gb_core::tickets::image_mime(name).is_none() || budget == 0 {
                        continue;
                    }
                    let got = tokio::time::timeout(std::time::Duration::from_secs(15), async {
                        self.web.get(url.as_str()).send().await.ok()?.error_for_status().ok()?.bytes().await.ok()
                    })
                    .await
                    .ok()
                    .flatten();
                    if let Some(b) = got.filter(|b| b.len() <= budget) {
                        budget -= b.len();
                        *url = gb_core::tickets::picture_uri(name, &b);
                    }
                }
            }
        }
        Some(gb_core::tickets::transcript_file(head, &lines))
    }
    /// Sends a transcript where it is meant to go. `asker`: the interaction to answer privately.
    async fn deliver_transcript(
        &self,
        to: &gb_core::TranscriptTo,
        file: Option<&(String, Vec<u8>)>,
        asker: Option<&Interaction>,
    ) {
        use gb_core::TranscriptTo as T;
        let attach = |f: &(String, Vec<u8>)| {
            vec![twilight_model::http::attachment::Attachment::from_bytes(f.0.clone(), f.1.clone(), 0)]
        };
        match to {
            T::Channel { channel, card } => {
                let card = match file {
                    Some(f) => (**card).clone().file(&f.0, f.1.clone()),
                    None => (**card).clone(),
                };
                if let Ok(c) = channel.parse::<Id<ChannelMarker>>() {
                    if let Ok(parts) = components(&card) {
                        let _ = self
                            .http
                            .create_message(c)
                            .flags(flags(&card))
                            .components(&parts)
                            .attachments(&files_of(&card))
                            .allowed_mentions(Some(&AllowedMentions::default()))
                            .await;
                    }
                }
            }
            T::Dm { user, text } => {
                let (Some(f), Ok(u)) = (file, user.parse::<Id<UserMarker>>()) else { return };
                if let Ok(dm) = self.http.create_private_channel(u).await {
                    if let Ok(dm) = dm.model().await {
                        let _ = self.http.create_message(dm.id).content(text).attachments(&attach(f)).await;
                    }
                }
            }
            T::Asker => {
                let Some(i) = asker else { return };
                let card = match file {
                    Some(f) => {
                        Card::new(gb_core::Area::General).line("📄 Transcript").file(&f.0, f.1.clone()).private()
                    }
                    None => Card::new(gb_core::Area::General)
                        .line("The transcript could not be made (I need Read Message History in this channel).")
                        .private(),
                };
                if let Ok(parts) = components(&card) {
                    let _ = self
                        .http
                        .interaction(self.app)
                        .create_followup(&i.token)
                        .flags(flags(&card))
                        .components(&parts)
                        .attachments(&files_of(&card))
                        .await;
                }
            }
        }
    }
    /// Downloads files straight away and keeps them in the data folder; with `post`, the small ones go in the channel.
    /// A picture someone uploaded, kept: it is sent to them in a private message (Discord keeps a message's pictures
    /// for as long as the message is there, and gives fresh links to them on request) and a copy goes in the data
    /// folder. The answer is the lasting link, or why it could not be kept.
    async fn host_picture(&self, guild: Id<GuildMarker>, user: &str, url: &str, label: &str) -> Result<String, String> {
        const MOST: usize = 8 << 20;
        if !is_discord_upload(url) {
            // a link someone typed: used as it is
            return Ok(url.to_string());
        }
        let r = tokio::time::timeout(std::time::Duration::from_secs(20), self.web.get(url).send())
            .await
            .map_err(|_| "The picture took too long to download.".to_string())?
            .map_err(|_| "I couldn't download the picture.".to_string())?;
        if !r.status().is_success() {
            return Err("I couldn't download the picture. Upload it again.".into());
        }
        let bytes = tokio::time::timeout(std::time::Duration::from_secs(20), r.bytes())
            .await
            .map_err(|_| "The picture took too long to download.".to_string())?
            .map_err(|_| "I couldn't download the picture.".to_string())?;
        if bytes.len() > MOST {
            return Err("That picture is too big. Pictures can be up to 8 MB.".into());
        }
        let ext =
            picture_ext(&bytes).ok_or_else(|| "That file isn't a picture (PNG, JPG, GIF or WebP).".to_string())?;
        let name = format!("picture.{ext}");
        // a copy in the data folder, so nothing is lost if the message is deleted
        let folder = self.data.join("files").join("pictures").join(guild.to_string());
        let _ = std::fs::create_dir_all(&folder);
        let _ =
            std::fs::write(folder.join(format!("{}-{}.{ext}", user.replace(['/', '\\', '.'], ""), now_ms())), &bytes);
        let to = user.parse::<Id<UserMarker>>().map_err(|_| "That is not a member.".to_string())?;
        let dm = async { self.http.create_private_channel(to).await.ok()?.model().await.ok() }
            .await
            .ok_or_else(|| "I couldn't send you a private message to keep the picture in. Allow messages from server members and try again.".to_string())?;
        let file = twilight_model::http::attachment::Attachment::from_bytes(name, bytes.to_vec(), 0);
        let text = format!(
            "🖼️ I'm keeping this picture for **{}** here. Keep this message: if it is deleted, the picture stops showing.",
            label.replace('*', "")
        );
        let sent = self
            .http
            .create_message(dm.id)
            .content(&text)
            .attachments(&[file])
            .await
            .map_err(|_| "I couldn't send you a private message to keep the picture in. Allow messages from server members and try again.".to_string())?
            .model()
            .await
            .map_err(|e| e.to_string())?;
        sent.attachments
            .first()
            .map(|a| a.url.clone())
            .ok_or_else(|| "Discord didn't keep the picture. Try again.".into())
    }
    /// Keeps a song someone uploaded into a playlist: a copy in the data folder (while the server's copies stay under
    /// 1 GB) and the file in a private message to them, whose link lasts as long as the message.
    async fn host_song(&self, guild: Id<GuildMarker>, user: &str, url: &str, label: &str) -> Result<String, String> {
        const MOST: usize = gb_core::music::MAX_UPLOAD_BYTES as usize;
        const FOLDER_MOST: u64 = 1 << 30;
        if !is_discord_upload(url) {
            return Ok(url.to_string());
        }
        let r = tokio::time::timeout(std::time::Duration::from_secs(60), self.web.get(url).send())
            .await
            .map_err(|_| "The song took too long to download.".to_string())?
            .map_err(|_| "I couldn't download the song.".to_string())?;
        if !r.status().is_success() {
            return Err("I couldn't download the song. Upload it again.".into());
        }
        let bytes = tokio::time::timeout(std::time::Duration::from_secs(120), r.bytes())
            .await
            .map_err(|_| "The song took too long to download.".to_string())?
            .map_err(|_| "I couldn't download the song.".to_string())?;
        if bytes.len() > MOST {
            return Err("That song is too big. Songs can be up to 25 MB.".into());
        }
        let path = url.split(['?', '#']).next().unwrap_or(url);
        let ext =
            path.rsplit('.').next().map(str::to_lowercase).filter(|e| gb_core::music::AUDIO_EXT.contains(&e.as_str()));
        let ext = ext.ok_or_else(|| "That file isn't a song.".to_string())?;
        let folder = self.data.join("files").join("songs").join(guild.to_string());
        let _ = std::fs::create_dir_all(&folder);
        let used: u64 = std::fs::read_dir(&folder)
            .map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum())
            .unwrap_or(0);
        if used + bytes.len() as u64 <= FOLDER_MOST {
            let _ = std::fs::write(
                folder.join(format!("{}-{}.{ext}", user.replace(['/', '\\', '.'], ""), now_ms())),
                &bytes,
            );
        }
        let to = user.parse::<Id<UserMarker>>().map_err(|_| "That is not a member.".to_string())?;
        let dm = async { self.http.create_private_channel(to).await.ok()?.model().await.ok() }
            .await
            .ok_or_else(|| "I couldn't send you a private message to keep the song in. Allow messages from server members and try again.".to_string())?;
        let name = path.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or("song").to_string();
        let file = twilight_model::http::attachment::Attachment::from_bytes(name, bytes.to_vec(), 0);
        let text = format!(
            "🎵 I'm keeping this song for **{}** here. Keep this message: if it is deleted, the song can't play from the playlist.",
            label.replace('*', "")
        );
        let sent = self
            .http
            .create_message(dm.id)
            .content(&text)
            .attachments(&[file])
            .await
            .map_err(|_| "I couldn't send you a private message to keep the song in. Allow messages from server members and try again.".to_string())?
            .model()
            .await
            .map_err(|e| e.to_string())?;
        sent.attachments.first().map(|a| a.url.clone()).ok_or_else(|| "Discord didn't keep the song. Try again.".into())
    }
    /// The kept pictures: an upload's link (without its changing parts) → the lasting link. Kept in the data folder.
    fn pictures(&self) -> &Mutex<HashMap<String, String>> {
        static KEPT: std::sync::OnceLock<Mutex<HashMap<String, String>>> = std::sync::OnceLock::new();
        KEPT.get_or_init(|| {
            let read = std::fs::read(self.data.join("kept-pictures.json")).ok();
            Mutex::new(read.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())
        })
    }
    fn remember_picture(&self, upload: &str, lasting: &str) {
        let mut kept = self.pictures().lock().unwrap_or_else(|p| p.into_inner());
        kept.insert(link_key(upload), lasting.to_string());
        if let Ok(b) = serde_json::to_vec(&*kept) {
            let path = self.data.join("kept-pictures.json");
            let part = path.with_extension("json.part");
            if std::fs::write(&part, b).is_ok() {
                let _ = std::fs::rename(part, path);
            }
        }
    }
    fn kept_picture(&self, upload: &str) -> Option<String> {
        if !is_discord_upload(upload) {
            return None;
        }
        self.pictures().lock().unwrap_or_else(|p| p.into_inner()).get(&link_key(upload)).cloned()
    }
    /// A public card's pictures that are uploads only good for a short while (sent with a command) go up with the
    /// message as its own files, so they stay.
    async fn attach_uploads(&self, card: &mut Card) {
        if card.private {
            return;
        }
        let mut keep = Vec::new();
        for url in std::mem::take(&mut card.images) {
            if !url.contains("/ephemeral-attachments/") || card.files.len() >= 10 {
                keep.push(url);
                continue;
            }
            let got = async {
                let r = tokio::time::timeout(std::time::Duration::from_secs(20), self.web.get(&url).send())
                    .await
                    .ok()?
                    .ok()?;
                let b = tokio::time::timeout(std::time::Duration::from_secs(20), r.bytes()).await.ok()?.ok()?;
                (b.len() <= 8 << 20).then_some(b)
            }
            .await;
            match got.as_deref().and_then(|b| picture_ext(b).map(|e| (b, e))) {
                Some((b, ext)) => card.files.push(gb_core::CardFile {
                    name: format!("picture-{}.{ext}", card.files.len() + 1),
                    data: std::sync::Arc::from(b),
                }),
                None => keep.push(url),
            }
        }
        card.images = keep;
    }
    /// A link to a picture kept on Discord, made fresh when it has run out (or soon will). Other links come back as
    /// they are. Fresh links are remembered for a while, so a busy channel does not ask each time.
    async fn fresh_link(&self, url: &str) -> String {
        static CACHE: std::sync::OnceLock<Mutex<HashMap<String, (String, i64)>>> = std::sync::OnceLock::new();
        let now = now_ms() / 1000;
        // an upload that was kept: its lasting link
        let kept = self.kept_picture(url);
        let url = kept.as_deref().unwrap_or(url);
        let Some(ends) = link_ends(url) else { return url.to_string() };
        if ends > now + 3600 {
            return url.to_string();
        }
        let key = link_key(url);
        let cache = CACHE.get_or_init(Mutex::default);
        if let Some((fresh, until)) = cache.lock().unwrap_or_else(|p| p.into_inner()).get(&key).cloned() {
            if until > now + 3600 {
                return fresh;
            }
        }
        let token = self.http.token().unwrap_or_default().to_string();
        let asked = async {
            let r = tokio::time::timeout(
                std::time::Duration::from_secs(8),
                self.web
                    .post("https://discord.com/api/v10/attachments/refresh-urls")
                    .header("Authorization", token)
                    .json(&json!({ "attachment_urls": [url] }))
                    .send(),
            )
            .await
            .ok()?
            .ok()?;
            let v: serde_json::Value = r.json().await.ok()?;
            v["refreshed_urls"][0]["refreshed"].as_str().map(str::to_string)
        }
        .await;
        match asked {
            Some(fresh) => {
                let until = link_ends(&fresh).unwrap_or(now + 3600 * 12);
                let mut c = cache.lock().unwrap_or_else(|p| p.into_inner());
                if c.len() > 5000 {
                    c.retain(|_, (_, u)| *u > now);
                }
                c.insert(key, (fresh.clone(), until));
                fresh
            }
            None => url.to_string(),
        }
    }
    async fn keep_files(&self, dir: &str, files: &[gb_core::KeepFile], post: Option<(String, String)>) {
        const MAX_FILE: u64 = 25 * 1024 * 1024;
        const MAX_REPOST: usize = 10 * 1024 * 1024;
        let folder = self.data.join(dir.replace("..", ""));
        let _ = std::fs::create_dir_all(&folder);
        let mut repost = Vec::new();
        let mut large = 0;
        let mut missed = Vec::new();
        for f in files.iter().take(10) {
            let got = async {
                let r = tokio::time::timeout(std::time::Duration::from_secs(20), self.web.get(&f.url).send())
                    .await
                    .map_err(|_| "took too long to download".to_string())?
                    .map_err(|e| e.to_string())?;
                if !r.status().is_success() {
                    return Err(format!("HTTP {}", r.status().as_u16()));
                }
                let b = tokio::time::timeout(std::time::Duration::from_secs(20), r.bytes())
                    .await
                    .map_err(|_| "took too long to download".to_string())?
                    .map_err(|e| e.to_string())?;
                if b.len() as u64 > MAX_FILE {
                    return Err("too big to keep".into());
                }
                Ok(b.to_vec())
            }
            .await;
            match got {
                Ok(bytes) => {
                    let _ = std::fs::write(folder.join(&f.stored), &bytes);
                    if bytes.len() <= MAX_REPOST {
                        repost.push((f.name.clone(), bytes));
                    } else {
                        large += 1;
                    }
                }
                Err(why) => missed.push(format!("{} ({why})", f.name)),
            }
        }
        let Some((channel, text)) = post else { return };
        let Ok(c) = channel.parse::<Id<ChannelMarker>>() else { return };
        let mut lines = vec![text];
        if large > 0 {
            lines.push(format!(
                "{} kept in the ticket archive on the bot's computer.",
                if large == 1 { "1 large file is".to_string() } else { format!("{large} large files are") }
            ));
        }
        if !missed.is_empty() {
            lines.push(format!("Could not keep: {}", missed.join(", ")));
        }
        let attachments: Vec<twilight_model::http::attachment::Attachment> = repost
            .into_iter()
            .enumerate()
            .map(|(k, (n, b))| twilight_model::http::attachment::Attachment::from_bytes(n, b, k as u64))
            .collect();
        let _ = self
            .http
            .create_message(c)
            .content(&lines.join("\n"))
            .attachments(&attachments)
            .allowed_mentions(Some(&AllowedMentions::default()))
            .await;
    }
    /// Answers with a popup to fill in.
    async fn answer_form(&self, interaction: &Interaction, id: &str, title: &str, fields: &[gb_core::Field]) {
        let rows: Vec<serde_json::Value> = fields.iter().take(5).map(popup_field).collect();
        let response: InteractionResponse = match serde_json::from_value(
            json!({ "type": 9, "data": { "custom_id": id, "title": title, "components": rows } }),
        ) {
            Ok(r) => r,
            Err(e) => return eprintln!("A popup could not be built: {e}"),
        };
        if let Err(e) =
            self.http.interaction(self.app).create_response(interaction.id, &interaction.token, &response).await
        {
            eprintln!("Could not open a popup: {e}");
        }
    }
    /// Makes a private channel: hidden from everyone, open to the listed members, the staff roles and the bot.
    async fn open_channel(
        &self,
        guild: Id<GuildMarker>,
        name: &str,
        category: Option<&str>,
        topic: &str,
        members: &[String],
        staff_roles: &[String],
    ) -> Result<Id<ChannelMarker>, String> {
        use twilight_model::channel::permission_overwrite::{PermissionOverwrite, PermissionOverwriteType as Kind};
        use twilight_model::guild::Permissions as P;
        let talk = P::VIEW_CHANNEL | P::SEND_MESSAGES | P::READ_MESSAGE_HISTORY | P::ATTACH_FILES | P::EMBED_LINKS;
        let mut over =
            vec![PermissionOverwrite { allow: P::empty(), deny: P::VIEW_CHANNEL, id: guild.cast(), kind: Kind::Role }];
        over.extend(members.iter().filter_map(|m| m.parse::<Id<UserMarker>>().ok()).map(|m| PermissionOverwrite {
            allow: talk,
            deny: P::empty(),
            id: m.cast(),
            kind: Kind::Member,
        }));
        over.extend(staff_roles.iter().filter_map(|r| r.parse::<Id<RoleMarker>>().ok()).map(|r| PermissionOverwrite {
            allow: talk | P::MANAGE_MESSAGES,
            deny: P::empty(),
            id: r.cast(),
            kind: Kind::Role,
        }));
        over.push(PermissionOverwrite {
            allow: talk | P::MANAGE_CHANNELS,
            deny: P::empty(),
            id: self.me.cast(),
            kind: Kind::Member,
        });
        let mut request = self
            .http
            .create_guild_channel(guild, name)
            .kind(twilight_model::channel::ChannelType::GuildText)
            .permission_overwrites(&over)
            .topic(topic);
        if let Some(parent) = category.and_then(|c| c.parse::<Id<ChannelMarker>>().ok()) {
            request = request.parent_id(parent);
        }
        const NO: &str = "I couldn't create the ticket channel. I need **Manage Channels**, and the category must have room (Discord allows 50 channels in one).";
        Ok(request.await.map_err(|_| NO.to_string())?.model().await.map_err(|e| e.to_string())?.id)
    }

    async fn on_interaction(self: &Arc<Self>, i: &Interaction) {
        self.touch_private(i);
        // the 1-5 star buttons in a member's DM after their ticket was closed: rate:<server>:<ticket>:<stars>
        if i.guild_id.is_none() {
            // the Appeal popup sent from a warning's DM: it runs /appeal for that server
            if let (Some(InteractionData::ModalSubmit(form)), Some(user)) = (&i.data, i.user.as_ref()) {
                let Some((g, case)) =
                    form.custom_id.strip_prefix(gb_core::moderation::APPEAL_DM).and_then(|r| r.split_once(':'))
                else {
                    return;
                };
                let Ok(gid) = g.parse::<Id<GuildMarker>>() else { return };
                use twilight_model::application::interaction::modal::ModalInteractionComponent as C;
                fn find(list: &[C]) -> Option<String> {
                    list.iter().find_map(|c| match c {
                        C::ActionRow(r) => find(&r.components),
                        C::Label(l) => find(std::slice::from_ref(&*l.component)),
                        C::TextInput(t) if t.custom_id == "why" => Some(t.value.clone()),
                        _ => None,
                    })
                }
                let why = find(&form.components).unwrap_or_default();
                let me = member_from(user, None, gid);
                let mut args = std::collections::BTreeMap::new();
                args.insert("case".to_string(), case.to_string());
                args.insert("why".to_string(), why);
                let ev = CommandEvent {
                    guild: g.to_string(),
                    member: me,
                    name: "appeal".into(),
                    args,
                    at_ms: now_ms(),
                    from_form: true,
                    ..Default::default()
                };
                let mut actions = {
                    let names = self.names.lock().unwrap_or_else(|p| p.into_inner());
                    self.bot.on_command(
                        &ev,
                        &|id| id.parse::<u64>().ok().and_then(|u| names.0.get(&(gid.get(), u)).cloned()),
                        &mut |lo, hi| fastrand::i64(lo..=hi.max(lo)),
                    )
                };
                let first = if actions.is_empty() { None } else { Some(actions.remove(0)) };
                let said = match first {
                    Some(Action::Reply { card }) => card.lines.join("\n"),
                    _ => "📨 Sent to staff.".to_string(),
                };
                self.answer(i, &Card::new(gb_core::Area::Moderation).line(said), false).await;
                for a in actions {
                    self.spawn(gid, a);
                }
                return;
            }
            let (Some(InteractionData::MessageComponent(press)), Some(user)) = (&i.data, i.user.as_ref()) else {
                return;
            };
            if press.custom_id.starts_with(gb_core::moderation::APPEAL_DM) {
                let field = gb_core::Field {
                    id: "why".into(),
                    label: "Why should it be taken back?".into(),
                    long: true,
                    required: true,
                    max: 800,
                    ..Default::default()
                };
                return self.answer_form(i, &press.custom_id, "Appeal", &[field]).await;
            }
            // modmail: the server picked for a DM
            if press.custom_id == "mmpick" {
                let pending = self.mm_pending.lock().unwrap_or_else(|p| p.into_inner()).remove(&user.id.get());
                let gid = press.values.first().cloned().unwrap_or_default();
                let Some(dm) = pending else {
                    self.answer(
                        i,
                        &Card::new(gb_core::Area::General).line("That expired. Send your message again."),
                        true,
                    )
                    .await;
                    return;
                };
                let name = self
                    .bot
                    .db
                    .get()
                    .guilds()
                    .unwrap_or_default()
                    .into_iter()
                    .find(|g| g.id == gid)
                    .map(|g| g.name)
                    .unwrap_or_else(|| "that server".into());
                self.answer(
                    i,
                    &Card::new(gb_core::Area::General).line(format!("Sending it to the staff of **{name}**...")),
                    true,
                )
                .await;
                self.modmail_deliver(&gid, &dm).await;
                return;
            }
            let p: Vec<&str> = press.custom_id.split(':').collect();
            // a reminder's Snooze buttons, pressed in its DM
            if let ["rsnz", g, n, m] = p[..] {
                let said = gb_core::reminders::snooze(
                    &self.bot.db,
                    g,
                    &user.id.to_string(),
                    n.parse().unwrap_or(0),
                    m.parse().unwrap_or(10),
                    now_ms(),
                );
                self.answer(i, &Card::new(gb_core::Area::General).line(said), true).await;
                return;
            }
            if let ["rate", g, n, k] = p[..] {
                let Ok(gid) = g.parse::<Id<GuildMarker>>() else { return };
                let (say, log) =
                    self.bot.on_rate(g, n.parse().unwrap_or(0), &user.id.to_string(), k.parse().unwrap_or(0), now_ms());
                self.answer(i, &Card::new(gb_core::Area::General).line(say), false).await;
                if let Some(a) = log {
                    self.spawn(gid, a);
                }
            }
            return;
        }
        let (Some(guild), Some(member)) = (i.guild_id, i.member.as_ref()) else { return };
        let Some(user) = member.user.as_ref() else { return };
        let who = member_from(user, Some(member), guild);
        let place = i
            .channel
            .as_ref()
            .map(|c| self.places.lock().unwrap_or_else(|p| p.into_inner()).place(c.id))
            .unwrap_or_default();
        let g = guild.get();
        let asker = who.id.clone();
        let actions = match &i.data {
            Some(InteractionData::ApplicationCommand(cmd)) => {
                // a grouped command arrives as one option holding the picked part's own options
                // a part inside a group arrives one level deeper; it is named "group part", as the core lists it
                let (sub, options) = match cmd.options.first().map(|o| (&o.name, &o.value)) {
                    Some((name, CommandOptionValue::SubCommand(inner))) => (Some(name.clone()), inner.as_slice()),
                    Some((group, CommandOptionValue::SubCommandGroup(parts))) => {
                        match parts.first().map(|o| (&o.name, &o.value)) {
                            Some((name, CommandOptionValue::SubCommand(inner))) => {
                                (Some(format!("{group} {name}")), inner.as_slice())
                            }
                            _ => (Some(group.clone()), &[][..]),
                        }
                    }
                    _ => (None, cmd.options.as_slice()),
                };
                let (mut target, mut target2) = (None, None);
                let mut args = std::collections::BTreeMap::new();
                // a right-click user command names its member in target_id; "Warn member" runs /warn for them
                let is_message = cmd.kind == twilight_model::application::command::CommandType::Message;
                let context_user =
                    cmd.target_id.filter(|_| !is_message).map(|t| t.cast::<twilight_model::id::marker::UserMarker>());
                // right-click a message > Apps: the message's text (and its cards' text) and the member's language
                if is_message {
                    if let Some(m) = cmd.target_id.and_then(|t| cmd.resolved.as_ref()?.messages.get(&t.cast())) {
                        let mut text = vec![m.content.clone()];
                        text.extend(m.embeds.iter().map(|e| {
                            [e.title.clone(), e.description.clone()]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join("\n")
                        }));
                        text.extend(card_texts(&m.components));
                        args.insert(
                            "text".to_string(),
                            text.into_iter().filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join("\n"),
                        );
                    }
                    args.insert("locale".to_string(), i.locale.clone().unwrap_or_else(|| "en".into()));
                    if let Some(t) = cmd.target_id {
                        args.insert("message_id".to_string(), t.to_string());
                    }
                    if let Some(m) = cmd.target_id.and_then(|t| cmd.resolved.as_ref()?.messages.get(&t.cast())) {
                        args.insert("author_id".to_string(), m.author.id.to_string());
                    }
                    if let Some(c) = i.channel.as_ref().map(|c| c.id) {
                        args.insert("channel_id".to_string(), c.to_string());
                    }
                }
                if let Some(id) = context_user {
                    target = resolved_member(cmd.resolved.as_ref(), id);
                }
                for o in options {
                    match &o.value {
                        CommandOptionValue::User(id) => {
                            let picked = resolved_member(cmd.resolved.as_ref(), *id);
                            if target.is_none() {
                                target = picked
                            } else if target2.is_none() {
                                target2 = picked
                            }
                        }
                        CommandOptionValue::String(text) => {
                            args.insert(o.name.clone(), text.clone());
                        }
                        CommandOptionValue::Integer(n) => {
                            args.insert(o.name.clone(), n.to_string());
                        }
                        CommandOptionValue::Boolean(b) => {
                            args.insert(o.name.clone(), b.to_string());
                        }
                        CommandOptionValue::Role(id) => {
                            args.insert(o.name.clone(), id.to_string());
                        }
                        CommandOptionValue::Channel(id) => {
                            args.insert(o.name.clone(), id.to_string());
                        }
                        // an uploaded file: its address (pictures only; anything else is left out)
                        CommandOptionValue::Attachment(id) => {
                            if let Some(a) = cmd.resolved.as_ref().and_then(|r| r.attachments.get(id)) {
                                let picture = a.content_type.as_deref().is_some_and(|t| t.starts_with("image/"))
                                    || is_picture_name(&a.filename);
                                if picture {
                                    args.insert(o.name.clone(), a.url.clone());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                // values typed in the command bar (an older Discord that still offers the boxes) run the command as typed
                let typed = context_user.is_none() && !is_message && (!args.is_empty() || target.is_some());
                let name = if cmd.name == "Warn member" { "warn".to_string() } else { cmd.name.clone() };
                let ev = CommandEvent {
                    guild: guild.to_string(),
                    place,
                    member: who,
                    name,
                    sub,
                    target,
                    target2,
                    args,
                    at_ms: now_ms(),
                    from_form: typed,
                };
                let names = self.names.lock().unwrap_or_else(|p| p.into_inner());
                self.guarded(guild, &format!("/{}", ev.name), || {
                    self.bot.on_command(
                        &ev,
                        &|id| id.parse::<u64>().ok().and_then(|u| names.0.get(&(g, u)).cloned()),
                        &mut |lo, hi| fastrand::i64(lo..=hi.max(lo)),
                    )
                })
            }
            Some(InteractionData::MessageComponent(press)) => {
                // Close on a game window: it is taken down at once
                if press.custom_id == "gbclose" {
                    return self.close_window(i).await;
                }
                // the "Continue" button after a popup that led to another popup
                if let Some(key) = press.custom_id.strip_prefix("fnext:") {
                    let found = self.next_forms.lock().unwrap_or_else(|p| p.into_inner()).remove(key);
                    match found {
                        Some((owner, id, title, fields, _)) if owner == who.id => {
                            return self.answer_form(i, &id, &title, &fields).await
                        }
                        Some(_) => {
                            return self
                                .answer(
                                    i,
                                    &Card::new(gb_core::Area::General)
                                        .line("That button belongs to someone else.")
                                        .private(),
                                    false,
                                )
                                .await
                        }
                        None => {
                            return self
                                .answer(
                                    i,
                                    &Card::new(gb_core::Area::General)
                                        .line("That step has run out. Start again.")
                                        .private(),
                                    false,
                                )
                                .await
                        }
                    }
                }
                // a GIF picked for a roleplay action: posted with it (only by the member who asked)
                if let Some(rest) = press.custom_id.strip_prefix("rpg:") {
                    let (id, n) = rest.split_once(':').unwrap_or((rest, ""));
                    let picked = {
                        let mut picks = self.rp_picks.lock().unwrap_or_else(|p| p.into_inner());
                        match picks.get(id) {
                            Some(p) if p.2 != who.id => Err("That picker belongs to someone else."),
                            Some(_) => Ok(picks.remove(id)),
                            None => Ok(None),
                        }
                    };
                    let card = match picked {
                        Err(why) => Card::new(gb_core::Area::Games).line(why).private(),
                        Ok(None) => Card::new(gb_core::Area::Games)
                            .line("That picker is no longer active. Use `/rp` again.")
                            .private(),
                        Ok(Some((_, action, from, to, gifs))) => {
                            let gif = n.parse::<usize>().ok().and_then(|k| gifs.get(k).cloned());
                            let channel = i.channel.as_ref().map(|c| c.id.to_string()).unwrap_or_default();
                            self.rp_send(guild, &channel, &action, &from, to.as_deref(), gif.as_deref()).await
                        }
                    };
                    self.answer(i, &card, true).await;
                    return;
                }
                let ev = ButtonEvent {
                    guild: guild.to_string(),
                    place,
                    member: who,
                    id: press.custom_id.clone(),
                    message: i.message.as_ref().map(|m| m.id.to_string()).unwrap_or_default(),
                    values: press.values.clone(),
                    at_ms: now_ms(),
                };
                self.run_button(i, guild, ev).await
            }
            Some(InteractionData::ModalSubmit(form)) => {
                use twilight_model::application::interaction::modal::ModalInteractionComponent as C;
                // boxes arrive inside rows (or labels); only what was typed is wanted
                type Files = std::collections::BTreeMap<String, Vec<(String, String, u64)>>;
                let resolved = form.resolved.as_ref();
                fn typed(
                    list: &[C],
                    out: &mut std::collections::BTreeMap<String, String>,
                    files: &mut Files,
                    resolved: Option<&twilight_model::application::interaction::InteractionDataResolved>,
                ) {
                    let join = |ids: Vec<String>| ids.join(",");
                    for c in list {
                        match c {
                            C::ActionRow(row) => typed(&row.components, out, files, resolved),
                            C::Label(label) => typed(std::slice::from_ref(&*label.component), out, files, resolved),
                            C::TextInput(input) => {
                                out.insert(input.custom_id.clone(), input.value.clone());
                            }
                            C::StringSelect(s) => {
                                out.insert(s.custom_id.clone(), s.values.join(","));
                            }
                            C::UserSelect(s) => {
                                out.insert(s.custom_id.clone(), join(s.values.iter().map(|v| v.to_string()).collect()));
                            }
                            C::RoleSelect(s) => {
                                out.insert(s.custom_id.clone(), join(s.values.iter().map(|v| v.to_string()).collect()));
                            }
                            C::ChannelSelect(s) => {
                                out.insert(s.custom_id.clone(), join(s.values.iter().map(|v| v.to_string()).collect()));
                            }
                            C::FileUpload(u) => {
                                let got: Vec<(String, String, u64)> = u
                                    .values
                                    .iter()
                                    .filter_map(|id| resolved?.attachments.get(id))
                                    .map(|a| (a.filename.clone(), a.url.clone(), a.size))
                                    .collect();
                                out.insert(u.custom_id.clone(), got.len().to_string());
                                files.insert(u.custom_id.clone(), got);
                            }
                            _ => {}
                        }
                    }
                }
                let mut values = std::collections::BTreeMap::new();
                let mut files = Files::new();
                typed(&form.components, &mut values, &mut files, resolved);
                // members picked in member pickers, with their names and roles
                let members: Vec<Member> = resolved
                    .map(|r| {
                        r.users
                            .iter()
                            .map(|(id, user)| {
                                let m = r.members.get(id);
                                let name = m
                                    .and_then(|m| m.nick.clone())
                                    .or_else(|| user.global_name.clone())
                                    .unwrap_or_else(|| user.name.clone());
                                Member {
                                    id: id.to_string(),
                                    name,
                                    avatar: user
                                        .avatar
                                        .map(|h| format!("https://cdn.discordapp.com/avatars/{id}/{h}.png?size=128")),
                                    roles: m
                                        .map(|m| m.roles.iter().map(|x| x.to_string()).collect())
                                        .unwrap_or_default(),
                                    bot: user.bot,
                                    perms: m.map(|m| m.permissions.bits()).unwrap_or(0),
                                    joined_at: m.and_then(|m| m.joined_at).map(|t| t.as_micros() / 1000),
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let names = self.names.lock().unwrap_or_else(|p| p.into_inner());
                self.guarded(guild, "a popup", || {
                    self.bot.on_form(
                        &FormEvent {
                            guild: guild.to_string(),
                            place,
                            member: who,
                            id: form.custom_id.clone(),
                            values,
                            members,
                            files,
                            at_ms: now_ms(),
                        },
                        &|id| id.parse::<u64>().ok().and_then(|u| names.0.get(&(g, u)).cloned()),
                        &mut |lo, hi| fastrand::i64(lo..=hi.max(lo)),
                    )
                })
            }
            _ => return,
        };
        // the server's language (or the member's own, when the server lets each member have theirs)
        let mut actions = actions;
        gb_core::lang::localize(&self.bot.settings, &guild.to_string(), i.locale.as_deref(), &mut actions);
        gb_core::card::dress(&self.bot.settings, &guild.to_string(), &mut actions);
        // an answer has three seconds: a picture that can't be fetched quickly is left out of the banner
        self.draw_banners(&mut actions, 1200).await;
        // A popup is the whole answer. Discord cannot open a popup in answer to a popup, so then a button opens it.
        if let Some(Action::Form { id, title, fields }) = actions.first() {
            if matches!(&i.data, Some(InteractionData::ModalSubmit(_)))
                || self.slow.lock().unwrap_or_else(|p| p.into_inner()).contains(&i.id.get())
            {
                let key = format!("{:x}", fastrand::u64(..));
                {
                    let mut next = self.next_forms.lock().unwrap_or_else(|p| p.into_inner());
                    let now = now_ms();
                    next.retain(|_, v| now - v.4 < 15 * 60_000);
                    next.insert(key.clone(), (asker.clone(), id.clone(), title.clone(), fields.clone(), now));
                }
                let card = Card::new(gb_core::Area::General).title(title.clone()).line("One more step: press the button to open the next form.\n-# Only you can see this. The button works for 15 minutes.").button(format!("fnext:{key}"), "Continue", gb_core::ButtonStyle::Primary).private();
                return self.answer(i, &card, false).await;
            }
            return self.answer_form(i, id, title, fields).await;
        }
        // A private channel is made first; what the bot says once it exists is the answer.
        let actions =
            if let Some(Action::OpenChannel { name, category, topic, members, staff_roles, note }) = actions.first() {
                match self.open_channel(guild, name, category.as_deref(), topic, members, staff_roles).await {
                    Ok(channel) => self.bot.on_channel_made(&guild.to_string(), note, &channel.to_string()),
                    Err(why) => {
                        self.bot.on_channel_failed(&guild.to_string(), note);
                        return self.answer(i, &Card::new(gb_core::Area::General).line(why).private(), false).await;
                    }
                }
            } else {
                actions
            };
        // The answer comes first in the list. Everything else is carried out before answering, so that when
        // Discord refuses a kick, ban or timeout the person is told so instead of being told it worked.
        let mut actions = actions.into_iter();
        let answer = actions.next();
        let mut failed = None;
        let mut followups = Vec::new();
        let mut lookups = Vec::new();
        let mut bites: Vec<(String, u64)> = Vec::new();
        let mut posts = Vec::new();
        let mut transcripts = Vec::new();
        let mut purge_jobs = Vec::new();
        for action in actions {
            if let Action::Transcript { channel, head, to } = action {
                transcripts.push((channel, head, to));
                continue;
            }
            if let Action::Purge { .. } = action {
                purge_jobs.push(action);
                continue;
            }
            if matches!(action, Action::Send { .. } | Action::Post { .. }) {
                posts.push(action);
                continue;
            }
            if let Action::FollowUp { card } = action {
                followups.push(card);
                continue;
            }
            if let Action::BiteWatch { id, after_ms } = action {
                bites.push((id, after_ms));
                continue;
            }
            if let Action::Music {
                cmd: cmd @ (gb_core::music::MusicCmd::Resolve { .. } | gb_core::music::MusicCmd::Lyrics { .. }),
                slot,
            } = action
            {
                lookups.push((cmd, slot));
                continue;
            }
            if failed.is_some()
                && matches!(
                    action,
                    Action::Kick { .. } | Action::Ban { .. } | Action::Unban { .. } | Action::Timeout { .. }
                )
            {
                self.bot.action_refused(&guild.to_string(), &action);
                continue;
            }
            let critical = matches!(
                action,
                Action::Kick { .. } | Action::Ban { .. } | Action::Unban { .. } | Action::Timeout { .. }
            );
            if critical {
                let kept = action.clone();
                if let Err(why) = self.perform(guild, action).await {
                    self.bot.action_refused(&guild.to_string(), &kept);
                    failed = Some(why);
                }
            } else {
                self.spawn(guild, action);
            }
        }
        // roleplay: GIFs are looked up first ("thinking…", only the member sees it); then a few to pick from, or the
        // action is posted straight away
        if let (None, Some(Action::RpGifs { action, from, to, query, pick })) = (&failed, &answer) {
            let defer = InteractionResponse {
                kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(twilight_model::http::interaction::InteractionResponseData {
                    flags: Some(MessageFlags::EPHEMERAL),
                    ..Default::default()
                }),
            };
            let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
            self.dismiss_answer(i, true);
            let key = self
                .bot
                .db
                .get()
                .data_get("0", "roleplay", "tenorKey")
                .ok()
                .flatten()
                .and_then(|v| v.as_str().map(str::to_string));
            let gifs = match (query, key) {
                (Some(q), Some(k)) => tenor_gifs(&self.web, &k, q).await,
                _ => Vec::new(),
            };
            let channel = i.channel.as_ref().map(|c| c.id.to_string()).unwrap_or_default();
            let card = if *pick && !gifs.is_empty() {
                let shown: Vec<String> = gifs.into_iter().take(8).collect();
                let id = format!("{:x}", fastrand::u64(..));
                let mut card = Card::new(gb_core::Area::Games)
                    .title("Pick a GIF")
                    .line("-# Only you can see this. Press a number to post it.")
                    .private();
                for (n, g) in shown.iter().enumerate() {
                    card = card.image(g.clone()).button(
                        format!("rpg:{id}:{n}"),
                        (n + 1).to_string(),
                        gb_core::ButtonStyle::Plain,
                    );
                }
                card = card.button(format!("rpg:{id}:none"), "Post without a GIF", gb_core::ButtonStyle::Plain);
                self.rp_picks
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(id, (guild.to_string(), action.clone(), from.clone(), to.clone(), shown));
                card
            } else {
                let gif = (!gifs.is_empty()).then(|| gifs[fastrand::usize(..gifs.len())].clone());
                self.rp_send(guild, &channel, action, from, to.as_deref(), gif.as_deref()).await
            };
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&i.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
            return;
        }
        // server backups: the layout is read from Discord first ("thinking…", only the member sees it)
        if let (None, Some(Action::Backup { id, by, restore })) = (&failed, &answer) {
            let g = guild.to_string();
            if *restore {
                let _ = self
                    .http
                    .interaction(self.app)
                    .create_response(
                        i.id,
                        &i.token,
                        &InteractionResponse {
                            kind: twilight_model::http::interaction::InteractionResponseType::DeferredUpdateMessage,
                            data: None,
                        },
                    )
                    .await;
                let say = |card: Card| {
                    let link = self.clone();
                    let token = i.token.clone();
                    async move {
                        if let Ok(parts) = components(&card) {
                            let _ =
                                link.http.interaction(link.app).update_response(&token).components(Some(&parts)).await;
                        }
                    }
                };
                say(Card::new(gb_core::Area::General).line("♻️ Restoring…").private()).await;
                let n = id.unwrap_or(0);
                let card = match self.layout(guild).await {
                    Err(why) => Card::new(gb_core::Area::General).line(format!("⚠️ {why}")).private(),
                    Ok(now) => match self.bot.backup_plan(&g, n, &now) {
                        Some((roles, channels)) => {
                            let (r, c, f) =
                                self.restore(guild, &roles, &channels, &format!("Backup #{n} restored")).await;
                            // the channels made again get their saved messages back, in the background
                            let made = async { self.http.guild_channels(guild).await.ok()?.models().await.ok() }
                                .await
                                .unwrap_or_default();
                            let mut refill = Vec::new();
                            for old in &channels {
                                let (Some(id), Some(name)) = (old["id"].as_str(), old["name"].as_str()) else {
                                    continue;
                                };
                                let kind = old["type"].as_u64().unwrap_or(99) as u8;
                                if let Some(new) = made.iter().find(|x| {
                                    x.name.as_deref() == Some(name)
                                        && u8::from(x.kind) == kind
                                        && x.id.to_string() != id
                                }) {
                                    if !self.bot.saved_messages(&g, id).is_empty() {
                                        self.bot.saved_messages_move(&g, id, &new.id.to_string());
                                        refill.push(new.id);
                                    }
                                }
                            }
                            let mut card = gb_core::backup::restored(r, c, &f);
                            if !refill.is_empty() {
                                card = card.line(format!("♻️ Putting back the saved messages of {} now. This takes about a second per message.", gb_core::card::count(refill.len() as i64, "channel")));
                                let link = self.clone();
                                tokio::spawn(async move {
                                    for c in refill {
                                        let _ = link.repost_saved(guild, c).await;
                                    }
                                });
                            }
                            card
                        }
                        None => Card::new(gb_core::Area::General)
                            .line(format!("There's no backup #{n}. See `/backup list`."))
                            .private(),
                    },
                };
                say(card).await;
                return;
            }
            let defer = InteractionResponse {
                kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(twilight_model::http::interaction::InteractionResponseData {
                    flags: Some(MessageFlags::EPHEMERAL),
                    ..Default::default()
                }),
            };
            let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
            self.dismiss_answer(i, true);
            let card = match self.layout(guild).await {
                Err(why) => Card::new(gb_core::Area::General).line(format!("⚠️ {why}")).private(),
                Ok(now) => match id {
                    None => self.bot.backup_saved(&g, by, &now, now_ms()),
                    Some(n) => self.bot.backup_preview(&g, *n, by, &now),
                },
            };
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&i.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
            return;
        }
        // server setup: the server is read first, so the answer takes a moment (a command is answered privately; a button updates its card)
        if let (None, Some(Action::Setup(job))) = (&failed, &answer) {
            let button = i.kind == twilight_model::application::interaction::InteractionType::MessageComponent;
            if button {
                let _ = self
                    .http
                    .interaction(self.app)
                    .create_response(
                        i.id,
                        &i.token,
                        &InteractionResponse {
                            kind: twilight_model::http::interaction::InteractionResponseType::DeferredUpdateMessage,
                            data: None,
                        },
                    )
                    .await;
            } else {
                let defer = InteractionResponse {
                    kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
                    data: Some(twilight_model::http::interaction::InteractionResponseData {
                        flags: Some(MessageFlags::EPHEMERAL),
                        ..Default::default()
                    }),
                };
                let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
                self.dismiss_answer(i, true);
            }
            let card = self.run_setup(guild, job).await;
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&i.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
            return;
        }
        // /server move: lock and leave this server's data with a one-time code, or bring a server in with one
        if let (None, Some(Action::MoveServer { by, code })) = (&failed, &answer) {
            let defer = InteractionResponse {
                kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(twilight_model::http::interaction::InteractionResponseData {
                    flags: Some(MessageFlags::EPHEMERAL),
                    ..Default::default()
                }),
            };
            let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
            let card = match code {
                None => self.move_out(guild, by).await,
                Some(c) => self.move_in(guild, c).await,
            }
            .unwrap_or_else(|why| Card::new(gb_core::Area::General).line(format!("⚠️ {why}")).private());
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&i.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
            return;
        }
        // /migrate scan: the server is read for what other bots left behind (this takes a while, so progress is shown)
        if let (None, Some(Action::Migrate { by })) = (&failed, &answer) {
            let defer = InteractionResponse {
                kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(twilight_model::http::interaction::InteractionResponseData {
                    flags: Some(MessageFlags::EPHEMERAL),
                    ..Default::default()
                }),
            };
            let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
            self.dismiss_answer(i, true);
            let token = i.token.clone();
            let input = self.migrate_read(guild, &token).await;
            let card = self.bot.migrate_scanned(&guild.to_string(), by, &input, now_ms());
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
            return;
        }
        // /id roblox: Roblox is asked first ("thinking…", only the member sees it)
        if let (None, Some(Action::Roblox { name })) = (&failed, &answer) {
            let defer = InteractionResponse {
                kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(twilight_model::http::interaction::InteractionResponseData {
                    flags: Some(MessageFlags::EPHEMERAL),
                    ..Default::default()
                }),
            };
            let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
            self.dismiss_answer(i, true);
            let found = async {
                let r = tokio::time::timeout(
                    std::time::Duration::from_secs(6),
                    self.web
                        .post("https://users.roblox.com/v1/usernames/users")
                        .json(&json!({ "usernames": [name], "excludeBannedUsers": true }))
                        .send(),
                )
                .await
                .map_err(|_| "Roblox did not answer in time.".to_string())?
                .map_err(|_| "I could not reach Roblox.".to_string())?;
                if !r.status().is_success() {
                    return Err(format!("Roblox answered {}.", r.status().as_u16()));
                }
                let body: serde_json::Value =
                    r.json().await.map_err(|_| "Roblox sent an answer I did not understand.".to_string())?;
                let Some(hit) = body["data"].as_array().and_then(|d| d.first()) else { return Ok(None) };
                let id = hit["id"]
                    .as_i64()
                    .map(|n| n.to_string())
                    .or_else(|| hit["id"].as_str().map(str::to_string))
                    .ok_or("Roblox sent an answer I did not understand.")?;
                Ok(Some((
                    id,
                    hit["name"].as_str().unwrap_or(name).to_string(),
                    hit["displayName"].as_str().unwrap_or("").to_string(),
                )))
            }
            .await;
            let card = gb_core::eclipseid::roblox_said(name, found);
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&i.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
            return;
        }
        // the bot owner's Tenor key: tried once before it is kept, and never shown again
        if let (None, Some(Action::TenorKey { key })) = (&failed, &answer) {
            let text = match key {
                None => {
                    let _ = self.bot.db.get().data_set("0", "roleplay", "tenorKey", &serde_json::Value::Null);
                    "Tenor is off. Roleplay actions are posted without GIFs.".to_string()
                }
                Some(k) if tenor_gifs(&self.web, k, "furry hug").await.is_empty() => {
                    "Tenor didn't accept that key. Check it at developers.google.com/tenor and try again.".to_string()
                }
                Some(k) => {
                    let _ = self.bot.db.get().data_set("0", "roleplay", "tenorKey", &json!(k));
                    "✅ Tenor is on: roleplay actions show GIFs to pick from in every server.".to_string()
                }
            };
            self.answer(i, &Card::new(gb_core::Area::Games).line(text).private(), false).await;
            return;
        }
        // /tts voices and /tts diagnose: "thinking…" first, then what the computer says
        if let (None, Some(Action::TtsInfo { diagnose, provider, voice, lang, natural })) = (&failed, &answer) {
            let defer = InteractionResponse {
                kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(twilight_model::http::interaction::InteractionResponseData {
                    flags: Some(MessageFlags::EPHEMERAL),
                    ..Default::default()
                }),
            };
            let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
            self.dismiss_answer(i, true);
            let text = if *diagnose {
                speech::diagnose(&self.web, &self.voice.cache_dir(), provider, voice.as_deref(), lang, natural).await
            } else if !cfg!(windows) {
                "Named voices are only available when the bot runs on Windows. Use `/tts voice language:…` instead."
                    .to_string()
            } else {
                let v = speech::voices().await;
                if v.is_empty() {
                    "No voices found. Windows may have speech disabled.".into()
                } else {
                    format!(
                        "Installed voices:\n{}\nPick one with `/tts voice name:…`.",
                        v.iter().map(|n| format!("- {n}")).collect::<Vec<_>>().join("\n")
                    )
                }
            };
            let card = Card::new(gb_core::Area::General).line(text);
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&i.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
            return;
        }
        // integrations: "thinking…" first (only the member sees it), then what the internet said
        if let (None, Some(Action::Fetch(f))) = (&failed, &answer) {
            use gb_core::integrations::Fetch as F;
            let quiet = !matches!(**f, F::Minecraft { .. });
            let defer = InteractionResponse {
                kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(twilight_model::http::interaction::InteractionResponseData {
                    flags: quiet.then_some(MessageFlags::EPHEMERAL),
                    ..Default::default()
                }),
            };
            let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
            let g = guild.to_string();
            let card = match (**f).clone() {
                F::Add { provider, target, lookup, channel, template, by } => {
                    let target = match (target, lookup) {
                        (Some(t), _) => Ok(t),
                        (None, Some(l)) => feeds::resolve(&self.web, &provider, &l).await,
                        (None, None) => Err("Unknown provider.".to_string()),
                    };
                    match target {
                        Ok(t) => {
                            let found = feeds::items(&self.web, &provider, &t).await;
                            self.bot.feed_added(&g, &provider, &t, &channel, template.as_deref(), &by, found, now_ms())
                        }
                        Err(why) => Card::new(gb_core::Area::General).line(why),
                    }
                }
                F::Minecraft { address } => {
                    let status = async {
                        serde_json::from_str::<serde_json::Value>(
                            &feeds::text(&self.web, &format!("https://api.mcsrvstat.us/3/{address}"), 1_000_000)
                                .await?,
                        )
                        .map_err(|_| "The status service sent an answer I did not understand.".to_string())
                    }
                    .await;
                    gb_core::integrations::minecraft_card(&address, status)
                }
                F::TwitchKeys { id, secret } => match feeds::set_twitch(&self.web, &id, &secret).await {
                    Ok(()) => {
                        let _ = self.bot.db.get().data_set(
                            "0",
                            "integrations",
                            "twitchKeys",
                            &json!({ "id": id, "secret": secret }),
                        );
                        Card::new(gb_core::Area::General)
                            .line("✅ Twitch keys saved. Add a live alert with `/feed add provider:twitch`.")
                    }
                    Err(why) => Card::new(gb_core::Area::General).line(why),
                },
                F::LevelsImport { file, replace } => {
                    use gb_core::levelimport as li;
                    let (from, got) = match file {
                        Some((_, url, _)) => (
                            "your file",
                            feeds::text(&self.web, &url, li::MOST_BYTES as usize).await.and_then(|t| li::parse(&t)),
                        ),
                        None => ("MEE6", self.mee6_levels(&g).await),
                    };
                    li::card(&self.bot.db, &g, from, got, replace)
                }
                F::SettingsImport { url, by } => match feeds::text(&self.web, &url, 2_000_000).await {
                    Ok(t) => gb_core::backup::load_settings(&self.bot.settings, &g, &by, &t, now_ms()),
                    Err(e) => Card::new(gb_core::Area::General).line(e).private(),
                },
                F::Poll { .. } | F::McSay { .. } => Card::new(gb_core::Area::General).line("Checking."),
            };
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&i.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
            return;
        }
        // the inactive-members tools: the member list is read first
        if let (None, Some(Action::Inactive(ask))) = (&failed, &answer) {
            use twilight_model::http::interaction::{InteractionResponseData, InteractionResponseType as T};
            let defer = InteractionResponse {
                kind: if ask.update { T::DeferredUpdateMessage } else { T::DeferredChannelMessageWithSource },
                data: (!ask.update)
                    .then(|| InteractionResponseData { flags: Some(MessageFlags::EPHEMERAL), ..Default::default() }),
            };
            let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
            self.dismiss_answer(i, !ask.update);
            let facts = self.member_facts(guild).await;
            let mut acts = self.bot.inactive(&guild.to_string(), ask, &facts, now_ms()).into_iter();
            if let Some(first) = acts.next() {
                let card = match first {
                    Action::Reply { card } | Action::Update { card } => Some(card),
                    other => {
                        self.spawn(guild, other);
                        None
                    }
                };
                if let Some(card) = card {
                    if let Ok(parts) = components(&card) {
                        let _ = self
                            .http
                            .interaction(self.app)
                            .update_response(&i.token)
                            .flags(MessageFlags::IS_COMPONENTS_V2)
                            .components(Some(&parts))
                            .await;
                    }
                }
            }
            for a in acts {
                self.spawn(guild, a);
            }
            return;
        }
        // an image quote: "thinking…" first (privately when it goes to the quote channel), then the picture
        if let (None, Some(Action::Quote(q))) = (&failed, &answer) {
            return self.answer_quote(i, q).await;
        }
        // Translate: "thinking…" first (only the member sees it), then the translation in its place
        if let (None, Some(Action::Translate { text, to })) = (&failed, &answer) {
            let defer = InteractionResponse {
                kind: twilight_model::http::interaction::InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(twilight_model::http::interaction::InteractionResponseData {
                    flags: Some(MessageFlags::EPHEMERAL),
                    ..Default::default()
                }),
            };
            let _ = self.http.interaction(self.app).create_response(i.id, &i.token, &defer).await;
            self.dismiss_answer(i, true);
            let card = match translate(&self.web, text, to).await {
                Ok((out, from)) => Card::new(gb_core::Area::General)
                    .title(format!("🌐 Translated{} to {to}", from.map(|f| format!(" from {f}")).unwrap_or_default()))
                    .line(out.chars().take(4000).collect::<String>())
                    .line("-# Google Translate · Only you can see this"),
                Err(why) => Card::new(gb_core::Area::General).line(why),
            };
            if let Ok(parts) = components(&card) {
                let _ = self
                    .http
                    .interaction(self.app)
                    .update_response(&i.token)
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .components(Some(&parts))
                    .await;
            }
            return;
        }
        match (failed, answer) {
            // the check-up says in plain words which permission or role order is missing, and how to fix it
            (Some(why), _) => {
                self.answer(
                    i,
                    &Card::new(gb_core::Area::Moderation)
                        .line(format!("That did not go through. {why}"))
                        .button("health:run", "Check what's wrong", gb_core::ButtonStyle::Plain)
                        .private(),
                    false,
                )
                .await
            }
            (None, Some(Action::Reply { card })) => self.answer(i, &card, false).await,
            (None, Some(Action::Update { card })) => self.answer(i, &card, true).await,
            (None, Some(other)) => self.spawn(guild, other),
            (None, None) => {}
        }
        // second messages, after the answer: only the person who pressed the button sees them
        for card in followups {
            let Ok(parts) = components(&card) else { continue };
            match self
                .http
                .interaction(self.app)
                .create_followup(&i.token)
                .flags(flags(&card))
                .components(&parts)
                .attachments(&files_of(&card))
                .await
            {
                Ok(sent) => {
                    if card.private && !keeps_files(&card) {
                        if let Ok(m) = sent.model().await {
                            self.dismiss_later(format!("f{}", m.id), &i.token, Some(m.id));
                        }
                    }
                }
                Err(e) => eprintln!("Could not send a follow-up: {e}"),
            }
        }
        // posts in channels (a panel, a giveaway, a player): when one can't be made, the person who asked is told why
        for post in posts {
            if let Err(why) = self.perform(guild, post).await {
                let card = Card::new(gb_core::Area::General).line(format!("⚠️ {why}")).private();
                let Ok(parts) = components(&card) else { continue };
                if let Err(e) = self
                    .http
                    .interaction(self.app)
                    .create_followup(&i.token)
                    .flags(flags(&card))
                    .components(&parts)
                    .attachments(&files_of(&card))
                    .await
                {
                    eprintln!("{why} (and the person could not be told: {e})");
                }
            }
        }
        // purges: run after the answer; a long one shows its progress on the answer (as Good Boy 3 does, for 14 minutes)
        for job in purge_jobs {
            let Action::Purge { channel, count, from, keep_pinned, progress, by } = job else { continue };
            let link = self.clone();
            let token = i.token.clone();
            tokio::spawn(async move {
                let started = now_ms();
                let last = std::sync::atomic::AtomicI64::new(0);
                let edit = |text: String, stop_button: bool| {
                    let link = link.clone();
                    let token = token.clone();
                    let by = by.clone();
                    async move {
                        let mut card = Card::new(gb_core::Area::Moderation).line(text).private();
                        if stop_button {
                            card = card.button(format!("mpurge:stop:{by}"), "Stop", gb_core::ButtonStyle::Plain);
                        }
                        if let Ok(parts) = components(&card) {
                            let _ =
                                link.http.interaction(link.app).update_response(&token).components(Some(&parts)).await;
                        }
                    }
                };
                let handle = tokio::runtime::Handle::current();
                let tick = |deleted: u64| {
                    let now = now_ms();
                    if progress
                        && now - last.load(std::sync::atomic::Ordering::Relaxed) > 5000
                        && now - started < 14 * 60_000
                    {
                        last.store(now, std::sync::atomic::Ordering::Relaxed);
                        handle.spawn(edit(format!("🧹 Purging… {} deleted so far.", deleted), true));
                    }
                };
                let (deleted, stopped) = link.run_purge(&channel, count, from.as_deref(), keep_pinned, &tick).await;
                let (text, log) =
                    link.bot.on_purged(&guild.to_string(), &channel, &by, from.as_deref(), deleted, stopped, progress);
                for a in log {
                    link.spawn(guild, a);
                }
                if now_ms() - started < 14 * 60_000 {
                    edit(text, false).await;
                } else if let Ok(u) = by.parse::<Id<UserMarker>>() {
                    if let Ok(dm) = link.http.create_private_channel(u).await {
                        if let Ok(dm) = dm.model().await {
                            let _ = link.http.create_message(dm.id).content(&text).await;
                        }
                    }
                }
            });
        }
        // transcripts: made once, then sent to each place (privately to the person who asked, when they did)
        for (channel, head, to) in transcripts {
            let file = self.transcript(&channel, &head).await;
            for t in &to {
                self.deliver_transcript(t, file.as_ref(), Some(i)).await;
            }
        }
        // a fishing cast waits for its bite, then the player's message shows it
        for (id, after) in bites {
            let (me, token) = (self.clone(), i.token.clone());
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(after)).await;
                if let Some(card) = me.bot.fish_bite(&guild.to_string(), &id, now_ms()) {
                    if let Ok(parts) = components(&card) {
                        let _ = me
                            .http
                            .interaction(me.app)
                            .update_response(&token)
                            .flags(MessageFlags::IS_COMPONENTS_V2)
                            .components(Some(&parts))
                            .attachments(&files_of(&card))
                            .await;
                    }
                }
            });
        }
        // songs looked up and lyrics found: the answer goes to the person who asked, the rest is carried out
        for (cmd, slot) in lookups {
            let first = match cmd {
                gb_core::music::MusicCmd::Resolve { query, by, .. } => {
                    let found = self.voice.resolve(&query).await;
                    let mut actions =
                        self.bot.on_music_found(&guild.to_string(), slot, &by, found, now_ms()).into_iter();
                    let first = actions.next();
                    for action in actions {
                        self.spawn(guild, action);
                    }
                    match first {
                        Some(Action::Reply { card } | Action::Update { card } | Action::FollowUp { card }) => {
                            Some(card)
                        }
                        Some(other) => {
                            self.spawn(guild, other);
                            None
                        }
                        None => None,
                    }
                }
                gb_core::music::MusicCmd::Lyrics { title, artist } => {
                    let found = self.voice.lyrics(&title, artist.as_deref()).await;
                    Some(gb_core::music::Music::lyrics_card(&title, found))
                }
                _ => None,
            };
            let Some(card) = first else { continue };
            let Ok(parts) = components(&card) else { continue };
            match self
                .http
                .interaction(self.app)
                .create_followup(&i.token)
                .flags(flags(&card))
                .components(&parts)
                .attachments(&files_of(&card))
                .await
            {
                Ok(r) if brief(&card) => {
                    if let Ok(m) = r.model().await {
                        self.dismiss_soon(format!("f{}", m.id), &i.token, Some(m.id));
                    }
                }
                Ok(_) => {}
                Err(e) => eprintln!("Could not send a follow-up: {e}"),
            }
        }
    }
}

/// Safe GIFs from Tenor (strict safe search). Empty when Tenor doesn't answer or the key is wrong.
/// An audit log reason as Discord wants it in a header: percent-encoded, at most 512 characters.
fn percent_reason(reason: &str) -> String {
    let mut out = String::new();
    for b in reason.chars().take(200).collect::<String>().bytes() {
        if b.is_ascii_alphanumeric() || b" -_.~".contains(&b) {
            out.push(if b == b' ' { ' ' } else { b as char });
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out.replace(' ', "%20")
}
async fn tenor_gifs(web: &reqwest::Client, key: &str, query: &str) -> Vec<String> {
    let Ok(url) = reqwest::Url::parse_with_params(
        "https://tenor.googleapis.com/v2/search",
        &[
            ("q", query),
            ("key", key),
            ("client_key", "goodboy"),
            ("limit", "24"),
            ("media_filter", "gif"),
            ("contentfilter", "high"),
        ],
    ) else {
        return Vec::new();
    };
    let Ok(Ok(r)) = tokio::time::timeout(std::time::Duration::from_secs(6), web.get(url).send()).await else {
        return Vec::new();
    };
    if !r.status().is_success() {
        return Vec::new();
    }
    let Ok(d) = r.json::<serde_json::Value>().await else { return Vec::new() };
    d["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x["media_formats"]["gif"]["url"].as_str())
        .filter(|u| u.starts_with("https://") && u.contains(".tenor.com/"))
        .map(str::to_string)
        .collect()
}
/// Translates text with Google's free endpoint (as Good Boy 3 does). Gives (text, the language it was in).
async fn translate(web: &reqwest::Client, text: &str, to: &str) -> Result<(String, Option<String>), String> {
    let q: String = text.chars().take(1800).collect();
    let url = reqwest::Url::parse_with_params(
        "https://translate.googleapis.com/translate_a/single",
        &[("client", "gtx"), ("sl", "auto"), ("tl", to), ("dt", "t"), ("q", q.as_str())],
    )
    .map_err(|_| "Couldn't translate that.".to_string())?;
    let busy = || "Translation is not answering right now. Try again in a minute.".to_string();
    let r = tokio::time::timeout(std::time::Duration::from_secs(8), web.get(url).send())
        .await
        .map_err(|_| busy())?
        .map_err(|_| busy())?;
    if !r.status().is_success() {
        return Err(busy());
    }
    let d: serde_json::Value = r.json().await.map_err(|_| busy())?;
    let out: String =
        d[0].as_array().map(|parts| parts.iter().filter_map(|p| p[0].as_str()).collect()).unwrap_or_default();
    if out.is_empty() {
        return Err("Couldn't translate that.".into());
    }
    Ok((out, d[2].as_str().map(str::to_string)))
}
/// Whether a member can see a channel: the server's and the channel's permission rules, as Discord works them out.
async fn can_see(link: &Link, guild: Id<GuildMarker>, user: Id<UserMarker>, channel: Id<ChannelMarker>) -> bool {
    const VIEW: u64 = 1 << 10;
    const ADMIN: u64 = 1 << 3;
    let Ok(member) = async { link.http.guild_member(guild, user).await.ok()?.model().await.ok() }.await.ok_or(())
    else {
        return false;
    };
    let Some(ch) = async { link.http.channel(channel).await.ok()?.model().await.ok() }.await else { return false };
    // a thread follows the channel it is in
    let ch = match ch.parent_id.filter(|_| ch.kind.is_thread()) {
        Some(parent) => match async { link.http.channel(parent).await.ok()?.model().await.ok() }.await {
            Some(p) => p,
            None => return false,
        },
        None => ch,
    };
    let g = guild.to_string();
    let roles: Vec<String> = member.roles.iter().map(|r| r.to_string()).collect();
    let base = link.bot.directory.power_of(&g, &user.to_string(), &roles);
    if base & ADMIN != 0 {
        return true;
    }
    let mut perms = base;
    let overwrites = ch.permission_overwrites.unwrap_or_default();
    use twilight_model::channel::permission_overwrite::PermissionOverwriteType as T;
    if let Some(o) = overwrites.iter().find(|o| o.kind == T::Role && o.id.get() == guild.get()) {
        perms = (perms & !o.deny.bits()) | o.allow.bits();
    }
    let (mut allow, mut deny) = (0u64, 0u64);
    for o in overwrites.iter().filter(|o| o.kind == T::Role && member.roles.iter().any(|r| r.get() == o.id.get())) {
        allow |= o.allow.bits();
        deny |= o.deny.bits();
    }
    perms = (perms & !deny) | allow;
    if let Some(o) = overwrites.iter().find(|o| o.kind == T::Member && o.id.get() == user.get()) {
        perms = (perms & !o.deny.bits()) | o.allow.bits();
    }
    perms & VIEW != 0
}
/// One labeled box of a popup: typed text, a dropdown, or one of Discord's pickers (Good Boy 3's popup kinds).
fn popup_field(f: &gb_core::Field) -> serde_json::Value {
    use gb_core::FieldKind as K;
    let (min, req) = (u8::from(f.required), f.required);
    let mut inner = match &f.kind {
        K::Text => {
            let mut t = json!({ "type": 4, "custom_id": f.id, "style": if f.long { 2 } else { 1 }, "required": req });
            if f.max > 0 {
                t["max_length"] = json!(f.max.min(4000));
            }
            if let Some(v) = f.value.as_ref().filter(|v| !v.is_empty()) {
                t["value"] = json!(v.chars().take(f.max.max(1) as usize).collect::<String>());
            }
            t
        }
        K::Select(list) => json!({ "type": 3, "custom_id": f.id, "min_values": min, "max_values": 1, "required": req,
            "options": list.iter().enumerate().map(|(n, (label, value))| {
                let mut o = json!({ "label": label, "value": value, "default": f.value.as_deref() == Some(value.as_str()) });
                if let Some(h) = f.hints.get(n).filter(|h| !h.is_empty()) { o["description"] = json!(h.chars().take(100).collect::<String>()); }
                o
            }).collect::<Vec<_>>() }),
        K::User { most } => {
            json!({ "type": 5, "custom_id": f.id, "min_values": min, "max_values": (*most).max(1), "required": req })
        }
        K::Role { most } => {
            let mut r = json!({ "type": 6, "custom_id": f.id, "min_values": min, "max_values": (*most).max(1), "required": req });
            // the current role shows, so saving without touching it keeps it
            if let Some(v) = &f.value {
                r["default_values"] = json!(v
                    .split(',')
                    .filter(|x| !x.is_empty())
                    .map(|id| json!({ "id": id, "type": "role" }))
                    .collect::<Vec<_>>());
            }
            r
        }
        K::Channel(kinds) => {
            let mut c = json!({ "type": 8, "custom_id": f.id, "min_values": min, "max_values": 1, "required": req, "channel_types": kinds });
            if let Some(v) = &f.value {
                c["default_values"] = json!([{ "id": v, "type": "channel" }]);
            }
            c
        }
        K::Files { most } => {
            json!({ "type": 19, "custom_id": f.id, "min_values": min, "max_values": (*most).max(1), "required": req })
        }
    };
    if let Some(p) = &f.placeholder {
        if !matches!(f.kind, K::Files { .. }) {
            inner["placeholder"] = json!(p);
        }
    }
    // Discord refuses the whole popup if a label is over 45 characters or a description over 100
    let (short, spill) = fit_label(&f.label);
    let mut label = json!({ "type": 18, "label": short, "component": inner });
    let desc = f.desc.clone().or(spill).map(|d| d.chars().take(100).collect::<String>());
    if let Some(d) = desc {
        label["description"] = json!(d);
    }
    label
}

/// A popup label that fits Discord's 45 characters. A longer one is cut at a word, and the whole text goes
/// underneath as the small description instead, so nothing is lost.
fn fit_label(label: &str) -> (String, Option<String>) {
    if label.chars().count() <= 45 {
        return (label.to_string(), None);
    }
    let cut: String = label.chars().take(44).collect();
    let at = cut.rfind(' ').filter(|n| *n >= 20).unwrap_or(cut.len());
    (format!("{}…", cut[..at].trim_end_matches([',', ':', ';', ' ', '(', '-'])), Some(label.to_string()))
}

/// A connection to Discord (the bot shows as online, with no status text of its own).
fn connect_shard(token: &str, intents: Intents) -> Shard {
    Shard::with_config(ShardId::ONE, twilight_gateway::ConfigBuilder::new(token.to_string(), intents).build())
}

fn facts_of(r: &twilight_model::guild::Role) -> gb_core::bot::RoleFacts {
    gb_core::bot::RoleFacts {
        name: r.name.clone(),
        position: r.position,
        managed: r.managed,
        perms: r.permissions.bits(),
        mentionable: r.mentionable,
        color: r.colors.primary_color,
    }
}
/// A reaction's emoji as the role modules look it up: a server's own emoji by id, anything else by its text.
/// An emoji as the bot reacts with it: "🔥", or a server's own as <:name:id>.
fn reaction_of(emoji: &str) -> twilight_http::request::channel::reaction::RequestReactionType<'_> {
    use twilight_http::request::channel::reaction::RequestReactionType as R;
    let inner = emoji.trim_start_matches('<').trim_end_matches('>').trim_start_matches('a').trim_start_matches(':');
    if let Some((name, id)) = inner.rsplit_once(':') {
        if let Ok(id) = id.parse() {
            return R::Custom { id, name: Some(name) };
        }
    }
    R::Unicode { name: emoji }
}
fn reaction_key(e: &twilight_model::channel::message::EmojiReactionType) -> String {
    use twilight_model::channel::message::EmojiReactionType as E;
    match e {
        E::Custom { id, .. } => id.to_string(),
        E::Unicode { name } => name.clone(),
    }
}

fn named(c: &Channel) -> Named {
    use twilight_model::channel::ChannelType as T;
    let kind = match c.kind {
        T::GuildText | T::GuildAnnouncement => "text",
        T::GuildVoice | T::GuildStageVoice => "voice",
        T::GuildCategory => "category",
        T::GuildForum | T::GuildMedia => "forum",
        _ => "other",
    };
    Named {
        id: c.id.to_string(),
        name: c.name.clone().unwrap_or_default(),
        kind,
        parent: c.parent_id.map(|p| p.to_string()).unwrap_or_default(),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// What the connection is doing, told to whoever started it (the launcher's status light, the command line).
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Connecting,
    Online {
        name: String,
        servers: usize,
    },
    Hiccup(String),
    /// Something the owner should know that is not a fault (a switch on the bot's page that is off).
    Notice(String),
}
/// How the connection is told to stop and where it reports.
pub struct Control {
    /// Send `true` to stop.
    pub stop: tokio::sync::watch::Receiver<bool>,
    pub report: Arc<dyn Fn(Status) + Send + Sync>,
    /// Things the launcher asks the running bot to do (post a panel from the dashboard): (server, action).
    pub act: Option<tokio::sync::mpsc::UnboundedReceiver<(String, Action)>>,
    /// Extra bots that only play music: (their number from 1, their token).
    pub helpers: Vec<(usize, String)>,
    /// Public dashboard link for the Good Boy hub. Empty dashboards are not listed.
    pub dashboard_url: Option<String>,
}
/// Who a token belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct Identity {
    pub id: String,
    pub name: String,
}
/// Why a post in a channel did not go through, in plain words.
fn post_refusal(channel: impl std::fmt::Display, e: &twilight_http::Error) -> String {
    use twilight_http::error::ErrorType;
    match e.kind() {
        ErrorType::Response { status, .. } if status.get() == 403 => format!("I'm not allowed to post in <#{channel}>. Give my role **View Channel** and **Send Messages** there (and **Embed Links**)."),
        ErrorType::Response { status, .. } if status.get() == 404 => format!("<#{channel}> doesn't exist any more. Pick another channel."),
        ErrorType::Validation => format!("That message couldn't be put together for <#{channel}> ({e}). This is a bug in this build; please report it."),
        ErrorType::RequestTimedOut | ErrorType::RequestError => "Discord could not be reached. Try again in a moment.".into(),
        _ => format!("Discord did not take the post in <#{channel}>: {e}"),
    }
}
fn refusal(e: &twilight_http::Error) -> String {
    use twilight_http::error::ErrorType;
    match e.kind() {
        ErrorType::Unauthorized => {
            "Discord says this token is not valid. Reset the token on the bot's page and paste the new one.".into()
        }
        ErrorType::Response { status, .. } if status.get() == 401 => {
            "Discord says this token is not valid. Reset the token on the bot's page and paste the new one.".into()
        }
        ErrorType::RequestTimedOut | ErrorType::RequestError => {
            "Discord could not be reached. Check this computer's internet connection and try again.".into()
        }
        _ => format!("Discord did not accept the request: {e}"),
    }
}
/// Asks Discord whose token this is, without connecting the bot or changing anything.
/// Changes a bot's own name (Discord allows this a couple of times an hour, so it is only done when it differs).
async fn rename_bot(token: &str, name: &str) -> Result<(), String> {
    let http = Client::new(token.to_string());
    http.update_current_user().username(name).await.map(|_| ()).map_err(|e| refusal(&e))
}
/// Gives a music bot the main bot's profile picture, so they look like one family. Done once per picture: the main
/// bot's picture id is kept in `music-bot-<slot>-picture.txt`, and only a new picture is sent again (Discord allows
/// few picture changes an hour). A music bot whose owner set their own picture on purpose still gets it replaced,
/// the same as its name.
async fn match_music_bot_picture(
    token: &str,
    slot: usize,
    main_id: Id<UserMarker>,
    main_picture: Option<twilight_model::util::ImageHash>,
    data: &std::path::Path,
) -> Result<bool, String> {
    let Some(hash) = main_picture else { return Ok(false) };
    let marker = data.join(format!("music-bot-{slot}-picture.txt"));
    let id = hash.to_string();
    if std::fs::read_to_string(&marker).is_ok_and(|t| t.trim() == id) {
        return Ok(false);
    }
    let (ext, mime) = if hash.is_animated() { ("gif", "image/gif") } else { ("png", "image/png") };
    let url = format!("https://cdn.discordapp.com/avatars/{main_id}/{id}.{ext}?size=1024");
    let web = reqwest::Client::builder().user_agent("GoodBoy/4 (+Discord bot)").build().map_err(|e| e.to_string())?;
    let got = web.get(&url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    let bytes = got.bytes().await.map_err(|e| e.to_string())?;
    use base64::Engine as _;
    let picture = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes));
    let http = Client::new(token.to_string());
    http.update_current_user().avatar(Some(&picture)).await.map_err(|e| refusal(&e))?;
    let _ = std::fs::write(&marker, &id);
    Ok(true)
}
pub async fn identify(token: &str) -> Result<Identity, String> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let http = Client::new(token.to_string());
    let me = http.current_user().await.map_err(|e| refusal(&e))?.model().await.map_err(|e| e.to_string())?;
    Ok(Identity { id: me.id.to_string(), name: me.name })
}

/// One helper music bot: it only listens for what its own sound needs (which servers it is in, and the voice
/// connection details) and plays what the main bot's music module asks of it.
/// Reads what was added to each bridged Minecraft server's log every few seconds. A log seen for the first time
/// is read from its end (old chat is never posted); a log that got shorter was started fresh by the server.
async fn watch_minecraft_logs(link: Arc<Link>, mut stop: tokio::sync::watch::Receiver<bool>) {
    use std::io::{Read, Seek, SeekFrom};
    let mut at: HashMap<(String, String), u64> = HashMap::new();
    let mut clock = tokio::time::interval(std::time::Duration::from_secs(3));
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! { _ = stop.changed() => return, _ = clock.tick() => {} }
        let watched = link.bot.mc_logs();
        at.retain(|k, _| watched.iter().any(|(g, p, _)| (g, p) == (&k.0, &k.1)));
        for (guild, path, _) in watched {
            let Ok(len) = std::fs::metadata(&path).map(|m| m.len()) else { continue };
            let key = (guild.clone(), path.clone());
            let from = match at.get(&key) {
                None => {
                    at.insert(key, len);
                    continue;
                }
                Some(&f) if f > len => 0,
                Some(&f) => f,
            };
            if from == len {
                continue;
            }
            // at most 64 KB at a time; the rest is read next time
            let upto = len.min(from + 65_536);
            let mut bytes = vec![0u8; (upto - from) as usize];
            let read = std::fs::File::open(&path).and_then(|mut f| {
                f.seek(SeekFrom::Start(from))?;
                f.read_exact(&mut bytes)
            });
            if read.is_err() {
                continue;
            }
            // only whole lines; a half-written one waits
            let Some(end) = bytes.iter().rposition(|b| *b == b'\n') else {
                if upto == len {
                    continue;
                } else {
                    at.insert(key, upto);
                    continue;
                }
            };
            at.insert(key, from + end as u64 + 1);
            let lines: Vec<String> = String::from_utf8_lossy(&bytes[..end]).lines().map(str::to_string).collect();
            let Ok(gid) = guild.parse::<Id<GuildMarker>>() else { continue };
            for a in link.bot.on_mc_lines(&guild, &lines) {
                link.spawn(gid, a);
            }
        }
    }
}
async fn run_helper(
    link: Arc<Link>,
    slot: usize,
    token: String,
    me: Id<UserMarker>,
    voice: Arc<voice::Voice>,
    mut stop: tokio::sync::watch::Receiver<bool>,
) {
    let config = twilight_gateway::ConfigBuilder::new(token, Intents::GUILDS | Intents::GUILD_VOICE_STATES).build();
    let mut shard = Shard::with_config(ShardId::ONE, config);
    voice.set_gateway(shard.sender());
    loop {
        let event = tokio::select! {
            _ = stop.changed() => { shard.close(twilight_gateway::CloseFrame::NORMAL); return; }
            next = shard.next_event(EventTypeFlags::all()) => match next {
                Some(Ok(e)) => e,
                Some(Err(_)) => continue,
                None => return,
            },
        };
        match event {
            Event::GuildCreate(g) => {
                link.bot.directory.helper_in(&g.id().to_string(), slot, true);
            }
            Event::GuildDelete(g) => {
                link.bot.directory.helper_in(&g.id.to_string(), slot, false);
            }
            Event::VoiceServerUpdate(v) => voice.on_server(v.guild_id, v.endpoint.as_deref(), &v.token),
            Event::VoiceStateUpdate(v) if v.0.user_id == me => {
                let Some(guild) = v.0.guild_id else { continue };
                voice.on_my_state(guild, v.0.channel_id, &v.0.session_id);
                link.bot.directory.set_voice(
                    &guild.to_string(),
                    &me.to_string(),
                    v.0.channel_id.map(|c| c.to_string()).as_deref(),
                );
            }
            _ => {}
        }
    }
}

/// Takes away the commands Good Boy 3 registered in one server (this bot's own are registered for all servers).
/// Nothing is sent when there are none, so this costs one look per server.
async fn clear_old_server_commands(http: &Client, app: Id<ApplicationMarker>, guild: Id<GuildMarker>) {
    let Ok(answer) = http.interaction(app).guild_commands(guild).await else { return };
    let Ok(old) = answer.models().await else { return };
    if old.is_empty() {
        return;
    }
    if let Err(e) = http.interaction(app).set_guild_commands(guild, &[]).await {
        eprintln!("Could not clear Good Boy version 3's old commands in server {guild}: {e}");
    }
}

/// Registers this bot's commands for every server, only when they changed since the last time (or Discord's list
/// doesn't match). Each time the list is sent, Discord gives the commands new versions, and anyone whose Discord app
/// still has the old ones gets "This command is outdated" until their app catches up. So a plain restart sends nothing.
async fn register_commands(http: &Client, app: Id<ApplicationMarker>, bot: &Bot) -> Result<(), String> {
    use std::hash::{Hash, Hasher};
    let list = commands();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(&list).unwrap_or_default().hash(&mut h);
    let mark = format!("{app}:{:016x}", h.finish());
    let file = bot.db.get().path().parent().map(|d| d.join("registered-commands.txt"));
    let same_as_last = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|t| t.trim() == mark);
    if same_as_last {
        // still check Discord has them all (someone may have removed them in the developer portal)
        if let Ok(answer) = http.interaction(app).global_commands().await {
            if let Ok(now) = answer.models().await {
                let mut have: Vec<&str> = now.iter().map(|c| c.name.as_str()).collect();
                let mut want: Vec<&str> = list.iter().map(|c| c.name.as_str()).collect();
                have.sort_unstable();
                want.sort_unstable();
                if have == want {
                    return Ok(());
                }
            }
        }
    }
    http.interaction(app)
        .set_global_commands(&list)
        .await
        .map_err(|e| format!("Could not register the commands: {e}"))?;
    if let Some(f) = file {
        let _ = std::fs::write(f, mark);
    }
    Ok(())
}

/// Music bots answer no commands, so any their Discord app still has (from what the app was used for before) are
/// taken away: they would show up in Discord and answer nothing, or say they are outdated.
async fn clear_helper_commands(token: String) {
    let http = Client::new(token);
    let Ok(answer) = http.current_user_application().await else { return };
    let Ok(application) = answer.model().await else { return };
    let Ok(answer) = http.interaction(application.id).global_commands().await else { return };
    let Ok(old) = answer.models().await else { return };
    if !old.is_empty() {
        if let Err(e) = http.interaction(application.id).set_global_commands(&[]).await {
            eprintln!("Could not clear a music bot's old commands: {e}");
        }
    }
    // and the ones it has in single servers (one look per server it is in, up to 200)
    let Ok(answer) = http.current_user_guilds().limit(200).await else { return };
    let Ok(guilds) = answer.models().await else { return };
    for g in guilds {
        clear_old_server_commands(&http, application.id, g.id).await;
    }
}

/// Connects to Discord and runs until it is told to stop. `bot` already holds the open database.
pub async fn run(token: String, bot: Arc<Bot>, mut ctl: Control) -> Result<(), String> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let http = Client::new(token.clone());
    let application =
        http.current_user_application().await.map_err(|e| refusal(&e))?.model().await.map_err(|e| e.to_string())?;
    let app = application.id;
    // the bot's owner (a team's owner when the bot belongs to a team) is the only one who may turn on media links
    bot.directory.set_bot_owner(
        application
            .team
            .as_ref()
            .map(|t| t.owner_user_id.to_string())
            .or_else(|| application.owner.as_ref().map(|u| u.id.to_string())),
    );
    register_commands(&http, app, &bot).await?;
    // Good Boy's own icons, on the bot's application: checked in the background, so the bot comes online at once
    tokio::spawn(icons::sync(
        reqwest::Client::new(),
        token.clone(),
        app.get(),
        bot.db.get().path().parent().map(std::path::Path::to_path_buf).unwrap_or_default(),
    ));
    let me_user = http.current_user().await.map_err(|e| refusal(&e))?.model().await.map_err(|e| e.to_string())?;
    let me = me_user.id;
    let data = bot.db.get().path().parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let (heard_tx, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let voice = voice::Voice::new(me, 0, &data, heard_tx.clone());
    // helper music bots: who they are (asked from Discord) and their sound
    let mut helper_voices: Vec<Option<Arc<voice::Voice>>> = vec![None];
    let mut helper_list: Vec<(usize, String, Id<UserMarker>, Arc<voice::Voice>)> = Vec::new();
    let mut known = Vec::new();
    let mut in_order: Vec<usize> = ctl.helpers.iter().map(|h| h.0).collect();
    in_order.sort_unstable();
    for (slot, helper_token) in &ctl.helpers {
        let mut who = match identify(helper_token).await {
            Ok(w) => w,
            Err(why) => {
                (ctl.report)(Status::Notice(format!("Music bot {slot} could not start: {why}")));
                continue;
            }
        };
        // each music bot is named after this bot: "Good Boy Music", or "Good Boy Music 1", "Good Boy Music 2"...
        let place = in_order.iter().position(|s| s == slot).unwrap_or(0) + 1;
        let want = gb_core::music::music_bot_name(&me_user.name, place, in_order.len());
        if who.name != want {
            match rename_bot(helper_token, &want).await {
                Ok(()) => who.name = want,
                Err(why) => eprintln!("Music bot {slot} could not be renamed to {want}: {why}"),
            }
        }
        // and wears the same picture
        {
            let (token, slot, data, picture) = (helper_token.clone(), *slot, data.clone(), me_user.avatar);
            tokio::spawn(async move {
                if let Err(why) = match_music_bot_picture(&token, slot, me, picture, &data).await {
                    eprintln!("Music bot {slot} could not take the main bot's picture: {why}");
                }
            });
        }
        let Some(id) = who.id.parse::<Id<UserMarker>>().ok() else { continue };
        let v = voice::Voice::new(id, *slot, &data, heard_tx.clone());
        while helper_voices.len() <= *slot {
            helper_voices.push(None);
        }
        helper_voices[*slot] = Some(v.clone());
        known.push(gb_core::bot::Helper { slot: *slot, name: who.name.clone(), id: who.id.clone() });
        helper_list.push((*slot, helper_token.clone(), id, v));
        tokio::spawn(clear_helper_commands(helper_token.clone()));
    }
    bot.directory.set_helpers(known);
    let hub = ctl
        .dashboard_url
        .clone()
        .map(|url| if url == hub::RELAY { hub::relay_url(&app.to_string()) } else { url })
        .filter(|url| url.starts_with("https://"))
        .map(|url| {
            Arc::new(hub::Hub::new(&data, app.to_string(), token.clone(), url, application.description.clone()))
        });
    let link = Arc::new(Link {
        bot,
        http,
        app,
        me,
        places: Mutex::default(),
        names: Mutex::default(),
        voice,
        helper_voices,
        data: data.clone(),
        purges: Mutex::default(),
        playing: Mutex::default(),
        next_forms: Mutex::default(),
        slow: Mutex::default(),
        member_roles: Mutex::default(),
        rp_picks: Mutex::default(),
        invites: Mutex::default(),
        mm_pending: Mutex::default(),
        dismiss: Mutex::default(),
        web: reqwest::Client::builder().user_agent("GoodBoy/4 (+Discord bot)").build().unwrap_or_default(),
    });
    // private messages that nobody has touched for a while are taken down
    {
        let link = link.clone();
        // the pictures for games and cards need the computer's fonts loaded, which takes seconds the first time
        tokio::task::spawn_blocking(gb_art::warm);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                link.sweep_private().await;
            }
        });
    }

    // Only what the modules in this build need: servers (channels and threads), messages, and what messages say
    // (for counting). Reading messages is something the bot's owner switches on, on the bot's page; when it is
    // off Discord closes the connection, and the bot connects again without it.
    let mut basic = Intents::DIRECT_MESSAGES
        | Intents::GUILD_INVITES
        | Intents::GUILDS
        | Intents::GUILD_MESSAGES
        | Intents::GUILD_MESSAGE_REACTIONS
        | Intents::GUILD_VOICE_STATES
        | Intents::GUILD_MODERATION;
    // what people are playing (game roles) is only asked for when the bot's owner has switched on Presence Intent,
    // which Discord says in the application's flags; asking without it would close the connection
    use twilight_model::oauth::ApplicationFlags as F;
    let presences = application.flags.is_some_and(|f| f.intersects(F::GATEWAY_PRESENCE | F::GATEWAY_PRESENCE_LIMITED));
    if presences {
        basic |= Intents::GUILD_PRESENCES;
    }
    link.bot.directory.set_presences(presences);
    // Reading messages and seeing members join are each switched on by the bot's owner on the bot's page.
    // When one is off Discord closes the connection, so the bot tries again with less until it is let in.
    const NO_MESSAGES: &str = "Message Content is switched off on the bot's page, so counting and custom commands cannot see what people type.";
    const NO_MEMBERS: &str =
        "Server Members is switched off on the bot's page, so welcome and goodbye messages cannot be sent.";
    let attempts: [(Intents, Vec<&str>); 4] = [
        (basic | Intents::MESSAGE_CONTENT | Intents::GUILD_MEMBERS, vec![]),
        (basic | Intents::MESSAGE_CONTENT, vec![NO_MEMBERS]),
        (basic | Intents::GUILD_MEMBERS, vec![NO_MESSAGES]),
        (basic, vec![NO_MESSAGES, NO_MEMBERS]),
    ];
    let mut attempt = 0;
    let mut shard = connect_shard(&token, attempts[0].0);
    link.voice.set_gateway(shard.sender());
    for (slot, helper_token, id, v) in helper_list {
        let (link, stop) = (link.clone(), ctl.stop.clone());
        tokio::spawn(async move { run_helper(link, slot, helper_token, id, v, stop).await });
    }
    // the Minecraft chat bridge: new lines in each bridged server's log
    {
        let (link, stop) = (link.clone(), ctl.stop.clone());
        tokio::spawn(async move { watch_minecraft_logs(link, stop).await });
    }
    let mut clock = tokio::time::interval(std::time::Duration::from_secs(30));
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // the music player's progress bar, and leaving voice when nothing has played for a while
    let mut music_clock = tokio::time::interval(std::time::Duration::from_secs(10));
    music_clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    (ctl.report)(Status::Connecting);
    let mut online = false;
    let mut last_backup_check = 0i64;
    let mut last_intent_retry = now_ms();
    let mut last_hub_update = 0i64;
    loop {
        let event = tokio::select! {
            _ = ctl.stop.changed() => { link.close_windows_for_restart().await; shard.close(twilight_gateway::CloseFrame::NORMAL); break; }
            _ = clock.tick() => {
                // If Discord initially accepted a reduced-intent connection, retry the full intent set
                // automatically. This recovers member join/leave events after an intent is enabled
                // without requiring the owner to manually restart Good Boy.
                if online && attempt > 0 && now_ms() - last_intent_retry >= 60_000 {
                    last_intent_retry = now_ms();
                    shard.close(twilight_gateway::CloseFrame::NORMAL);
                    attempt = 0;
                    online = false;
                    shard = connect_shard(&token, attempts[0].0);
                    link.voice.set_gateway(shard.sender());
                    (ctl.report)(Status::Connecting);
                    continue;
                }
                // the weekly server backups (looked at every 6 hours, as in Good Boy 3)
                if now_ms() - last_backup_check >= 6 * 3_600_000 {
                    last_backup_check = now_ms();
                    let link = link.clone();
                    tokio::spawn(async move {
                        for g in link.bot.weekly_backups_due(now_ms()) {
                            let Ok(gid) = g.parse::<Id<GuildMarker>>() else { continue };
                            if let Ok(layout) = link.layout(gid).await { link.bot.backup_saved(&g, "auto", &layout, now_ms()); }
                        }
                    });
                }
                if online && now_ms() - last_hub_update >= 10 * 60_000 {
                    last_hub_update = now_ms();
                    if let Some(hub) = hub.clone() {
                        let guilds: Vec<String> = link.bot.db.get().guilds().unwrap_or_default().into_iter().map(|g| g.id).collect();
                        let report = ctl.report.clone();
                        tokio::spawn(async move { if let Err(why) = hub.register(&guilds).await { report(Status::Notice(format!("Good Boy hub: {why}"))); } });
                    }
                }
                // reminders and timed bans that have come due
                for (guild, action) in link.bot.on_tick(now_ms(), &mut |lo, hi| fastrand::i64(lo..=hi.max(lo))) {
                    if let Ok(guild) = guild.parse::<Id<GuildMarker>>() { link.spawn(guild, action); }
                }
                continue;
            }
            _ = music_clock.tick() => {
                for (guild, action) in link.bot.on_music_tick(now_ms()) {
                    if let Ok(guild) = guild.parse::<Id<GuildMarker>>() { link.spawn(guild, action); }
                }
                continue;
            }
            Some((guild, action)) = async { match ctl.act.as_mut() { Some(r) => r.recv().await, None => std::future::pending().await } } => {
                // asked for from the launcher (a panel posted from the dashboard)
                if let Ok(guild) = guild.parse::<Id<GuildMarker>>() { link.spawn(guild, action); }
                continue;
            }
            Some((guild, slot, what)) = heard.recv() => {
                // a song started, ended or failed, or the bot left voice
                let Some(guild) = Id::<GuildMarker>::new_checked(guild) else { continue };
                for action in link.bot.on_music(&guild.to_string(), slot, what, now_ms()) { link.spawn(guild, action); }
                continue;
            }
            next = shard.next_event(EventTypeFlags::all()) => match next {
                Some(e) => e,
                None if attempt + 1 < attempts.len() && !online && shard.state() == twilight_gateway::ShardState::FatallyClosed => {
                    attempt += 1;
                    shard = connect_shard(&token, attempts[attempt].0);
                    link.voice.set_gateway(shard.sender());
                    continue;
                }
                None if shard.state() == twilight_gateway::ShardState::FatallyClosed => return Err("Discord closed the connection and will not take this bot back. Check the token in Bot settings.".into()),
                None => break,
            },
        };
        let event = match event {
            Ok(e) => e,
            Err(e) => {
                (ctl.report)(Status::Hiccup(e.to_string()));
                continue;
            }
        };
        match event {
            Event::Ready(r) => {
                link.bot.directory.set_me(&r.user.id.to_string());
                link.bot.on_server_list(&r.guilds.iter().map(|g| g.id.to_string()).collect::<Vec<_>>());
                if let Some(hub) = hub.clone() {
                    last_hub_update = now_ms();
                    let guilds: Vec<String> = r.guilds.iter().map(|g| g.id.to_string()).collect();
                    let report = ctl.report.clone();
                    tokio::spawn(async move {
                        if let Err(why) = hub.register(&guilds).await {
                            report(Status::Notice(format!("Good Boy hub: {why}")));
                        }
                    });
                }
                // the bot owner's Twitch keys (live alerts), kept from before
                if let Ok(Some(k)) = link.bot.db.get().data_get("0", "integrations", "twitchKeys") {
                    if let (Some(id), Some(secret)) = (k["id"].as_str(), k["secret"].as_str()) {
                        *feeds::TWITCH.lock().unwrap_or_else(|p| p.into_inner()) =
                            (id.into(), secret.into(), String::new(), 0);
                    }
                }
                link.bot.directory.set_reads_messages(attempts[attempt].0.contains(Intents::MESSAGE_CONTENT));
                (ctl.report)(Status::Online { name: r.user.name.clone(), servers: r.guilds.len() });
                if !online && !attempts[attempt].1.is_empty() {
                    (ctl.report)(Status::Notice(format!(
                        "{} Everything else works. Turn it on under Bot > Privileged Gateway Intents, then restart.",
                        attempts[attempt].1.join(" ")
                    )));
                }
                if !online {
                    for (g, a) in link.bot.on_started(now_ms()) {
                        if let Ok(g) = g.parse() {
                            link.spawn(g, a);
                        }
                    }
                }
                online = true;
            }
            Event::MemberAdd(m) => {
                let who = Member {
                    id: m.user.id.to_string(),
                    name: m.nick.clone().or_else(|| m.user.global_name.clone()).unwrap_or_else(|| m.user.name.clone()),
                    avatar: m
                        .user
                        .avatar
                        .map(|h| format!("https://cdn.discordapp.com/avatars/{}/{h}.png?size=128", m.user.id)),
                    roles: Vec::new(),
                    bot: m.user.bot,
                    perms: 0,
                    joined_at: Some(m.joined_at.map(|t| t.as_micros() / 1000).unwrap_or_else(now_ms)),
                };
                link.member_roles
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(format!("{}:{}", m.guild_id, m.user.id), m.roles.iter().map(|r| r.to_string()).collect());
                if link.bot.tracks_invites(&m.guild_id.to_string()) && !who.bot {
                    tokio::spawn(link.clone().invite_join(m.guild_id, who.clone()));
                }
                for action in link.bot.on_member(&m.guild_id.to_string(), &who, true) {
                    link.spawn(m.guild_id, action);
                }
            }
            Event::BanAdd(b) => {
                link.bot.on_ban(
                    &b.guild_id.to_string(),
                    &b.user.id.to_string(),
                    &b.user.global_name.clone().unwrap_or_else(|| b.user.name.clone()),
                );
            }
            Event::MemberRemove(m) => {
                let roles = link
                    .member_roles
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .remove(&format!("{}:{}", m.guild_id, m.user.id))
                    .unwrap_or_default();
                let who = Member {
                    id: m.user.id.to_string(),
                    name: m.user.global_name.clone().unwrap_or_else(|| m.user.name.clone()),
                    avatar: None,
                    roles,
                    bot: m.user.bot,
                    perms: 0,
                    joined_at: None,
                };
                for action in link.bot.on_member(&m.guild_id.to_string(), &who, false) {
                    link.spawn(m.guild_id, action);
                }
            }
            // `unavailable` is set when Discord has an outage; it is missing when the bot was removed or the server deleted
            Event::GuildDelete(g) if g.unavailable != Some(true) => link.bot.on_left_server(&g.id.to_string()),
            Event::GuildUpdate(g) => {
                link.bot.directory.set_guild_facts(
                    &g.id.to_string(),
                    gb_core::bot::GuildFacts {
                        boosts: g.premium_subscription_count.unwrap_or(0),
                        tier: u8::from(g.premium_tier),
                        icon: g.icon.map(|h| format!("https://cdn.discordapp.com/icons/{}/{h}.png?size=128", g.id)),
                        verification: u8::from(g.verification_level),
                        content_filter: u8::from(g.explicit_content_filter),
                        mfa: u8::from(g.mfa_level),
                        known: true,
                    },
                );
                if let Some(v) = &g.vanity_url_code {
                    link.bot.directory.add_own_invite(&g.id.to_string(), v);
                }
            }
            Event::GuildCreate(g) => {
                if let twilight_model::gateway::payload::incoming::GuildCreate::Available(guild) = *g {
                    let gid = guild.id.to_string();
                    link.bot.on_server(&gid, &guild.name);
                    // Good Boy 3 registered its commands in each server; this bot registers them once for every server.
                    // Left there, the old ones show up next to the new ones in Discord, and the ones this bot does not
                    // have answer nothing ("The application did not respond"). They are cleared once, when seen.
                    {
                        let (link, id) = (link.clone(), guild.id);
                        tokio::spawn(async move {
                            clear_old_server_commands(&link.http, link.app, id).await;
                        });
                    }
                    // the invites as they are now, so the first join can be told apart
                    // (also so the invite filter lets the server's own invites and vanity link through)
                    {
                        let (link, id, vanity, track) =
                            (link.clone(), guild.id, guild.vanity_url_code.clone(), link.bot.tracks_invites(&gid));
                        tokio::spawn(async move {
                            let list = link.read_invites(id).await;
                            let codes =
                                list.as_ref().map(|l| l.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
                            link.bot.directory.set_own_invites(&id.to_string(), codes.into_iter().chain(vanity));
                            if let (true, Some(list)) = (track, list) {
                                link.invites.lock().unwrap_or_else(|p| p.into_inner()).insert(id.get(), list);
                            }
                        });
                    }
                    link.bot.directory.set_channels(&gid, guild.channels.iter().map(named).collect());
                    if let Some(n) = guild.member_count {
                        link.bot.directory.set_members(&gid, n);
                    }
                    link.bot.directory.set_afk_channel(&gid, guild.afk_channel_id.map(|c| c.to_string()));
                    let everyone = guild
                        .roles
                        .iter()
                        .find(|r| r.id.get() == guild.id.get())
                        .map(|r| r.permissions.bits())
                        .unwrap_or(0);
                    link.bot.directory.set_powers(
                        &gid,
                        &guild.owner_id.to_string(),
                        everyone,
                        guild.roles.iter().map(|r| (r.id.to_string(), r.permissions.bits())).collect(),
                    );
                    let facts = guild.roles.iter().map(|r| (r.id.to_string(), facts_of(r))).collect();
                    {
                        let mut known = link.member_roles.lock().unwrap_or_else(|p| p.into_inner());
                        for m in &guild.members {
                            known.insert(
                                format!("{}:{}", guild.id, m.user.id),
                                m.roles.iter().map(|r| r.to_string()).collect(),
                            );
                        }
                    }
                    // the first look at the server's members: names for the launcher, and the people to remember
                    let first_look: Vec<Member> = guild
                        .members
                        .iter()
                        .map(|m| Member {
                            id: m.user.id.to_string(),
                            name: m
                                .nick
                                .clone()
                                .or_else(|| m.user.global_name.clone())
                                .unwrap_or_else(|| m.user.name.clone()),
                            avatar: m
                                .user
                                .avatar
                                .map(|h| format!("https://cdn.discordapp.com/avatars/{}/{h}.png?size=128", m.user.id)),
                            roles: m.roles.iter().map(|r| r.to_string()).collect(),
                            bot: m.user.bot,
                            perms: 0,
                            joined_at: m.joined_at.map(|t| t.as_micros() / 1000),
                        })
                        .collect();
                    link.bot.roster_seed(&gid, &first_look);
                    let top = guild.members.iter().find(|m| m.user.id == link.me).map(|m| {
                        m.roles
                            .iter()
                            .filter_map(|id| guild.roles.iter().find(|r| r.id == *id))
                            .map(|r| r.position)
                            .max()
                            .unwrap_or(0)
                    });
                    link.bot.directory.set_role_facts(&gid, facts, top);
                    if let Some(m) = guild.members.iter().find(|m| m.user.id == link.me) {
                        link.bot.directory.set_my_roles(&gid, m.roles.iter().map(|r| r.to_string()).collect());
                    }
                    // counting carries on from what members posted while the bot was off
                    {
                        let (link, id) = (link.clone(), guild.id);
                        tokio::spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                            link.catch_up_games(id).await;
                        });
                    }
                    link.bot.directory.set_guild_facts(
                        &gid,
                        gb_core::bot::GuildFacts {
                            boosts: guild.premium_subscription_count.unwrap_or(0),
                            tier: u8::from(guild.premium_tier),
                            icon: guild
                                .icon
                                .map(|h| format!("https://cdn.discordapp.com/icons/{}/{h}.png?size=128", guild.id)),
                            verification: u8::from(guild.verification_level),
                            content_filter: u8::from(guild.explicit_content_filter),
                            mfa: u8::from(guild.mfa_level),
                            known: true,
                        },
                    );
                    for v in &guild.voice_states {
                        if let Some(c) = v.channel_id {
                            let who = match &v.member {
                                Some(m) => Member {
                                    id: m.user.id.to_string(),
                                    name: m
                                        .nick
                                        .clone()
                                        .or_else(|| m.user.global_name.clone())
                                        .unwrap_or_else(|| m.user.name.clone()),
                                    avatar: None,
                                    roles: m.roles.iter().map(|r| r.to_string()).collect(),
                                    bot: m.user.bot,
                                    perms: 0,
                                    joined_at: None,
                                },
                                None => Member { id: v.user_id.to_string(), ..Default::default() },
                            };
                            let category = link.places.lock().unwrap_or_else(|p| p.into_inner()).place(c).category;
                            link.bot.directory.set_voice_flags(
                                &gid,
                                gb_core::bot::VoiceFlags {
                                    member: who.clone(),
                                    muted: v.self_mute || v.mute,
                                    deaf: v.self_deaf || v.deaf,
                                    category,
                                },
                            );
                            link.bot.on_voice(&gid, &who, Some(&c.to_string()), true);
                        }
                    }
                    let mut roles: Vec<&twilight_model::guild::Role> =
                        guild.roles.iter().filter(|r| r.id.get() != guild.id.get() && !r.managed).collect();
                    roles.sort_by_key(|r| std::cmp::Reverse(r.position));
                    link.bot.directory.set_roles(
                        &gid,
                        roles
                            .into_iter()
                            .map(|r| Named {
                                id: r.id.to_string(),
                                name: r.name.clone(),
                                kind: "",
                                parent: String::new(),
                            })
                            .collect(),
                    );
                    let mut places = link.places.lock().unwrap_or_else(|p| p.into_inner());
                    for c in guild.channels.iter().chain(guild.threads.iter()) {
                        places.learn(c);
                    }
                }
            }
            Event::RoleCreate(r) => {
                link.bot.directory.set_role_power(
                    &r.guild_id.to_string(),
                    &r.role.id.to_string(),
                    Some(r.role.permissions.bits()),
                );
                link.bot.directory.put_role_facts(
                    &r.guild_id.to_string(),
                    &r.role.id.to_string(),
                    Some(facts_of(&r.role)),
                );
            }
            Event::RoleUpdate(r) => {
                link.bot.directory.set_role_power(
                    &r.guild_id.to_string(),
                    &r.role.id.to_string(),
                    Some(r.role.permissions.bits()),
                );
                link.bot.directory.put_role_facts(
                    &r.guild_id.to_string(),
                    &r.role.id.to_string(),
                    Some(facts_of(&r.role)),
                );
            }
            Event::RoleDelete(r) => {
                link.bot.directory.set_role_power(&r.guild_id.to_string(), &r.role_id.to_string(), None);
                link.bot.directory.put_role_facts(&r.guild_id.to_string(), &r.role_id.to_string(), None);
            }
            Event::MessageDelete(d) => {
                let Some(guild) = d.guild_id else { continue };
                for action in
                    link.bot.on_messages_deleted(&guild.to_string(), &d.channel_id.to_string(), &[d.id.to_string()])
                {
                    link.spawn(guild, action);
                }
            }
            Event::MessageDeleteBulk(d) => {
                let Some(guild) = d.guild_id else { continue };
                let ids: Vec<String> = d.ids.iter().map(|i| i.to_string()).collect();
                for action in link.bot.on_messages_deleted(&guild.to_string(), &d.channel_id.to_string(), &ids) {
                    link.spawn(guild, action);
                }
            }
            Event::MessageUpdate(m) => {
                let m = &m.0;
                let Some(guild) = m.guild_id else { continue };
                let author = member_from(&m.author, m.member.as_ref(), guild);
                let url = format!("https://discord.com/channels/{guild}/{}/{}", m.channel_id, m.id);
                let at = m.edited_timestamp.map(|t| t.as_micros() / 1000).unwrap_or_else(now_ms);
                if let Some(t) = m.embeds.first().and_then(|e| e.title.as_deref()) {
                    link.bot.on_embed(
                        &guild.to_string(),
                        &m.channel_id.to_string(),
                        &m.id.to_string(),
                        t,
                        m.embeds[0].url.as_deref(),
                    );
                }
                for action in link.bot.on_message_edited(
                    &guild.to_string(),
                    &m.channel_id.to_string(),
                    &m.id.to_string(),
                    &author,
                    &m.content,
                    &url,
                    at,
                ) {
                    link.spawn(guild, action);
                }
            }
            Event::MemberUpdate(m) => {
                let who = Member {
                    id: m.user.id.to_string(),
                    name: m.nick.clone().or_else(|| m.user.global_name.clone()).unwrap_or_else(|| m.user.name.clone()),
                    avatar: None,
                    roles: m.roles.iter().map(|r| r.to_string()).collect(),
                    bot: m.user.bot,
                    perms: 0,
                    joined_at: None,
                };
                link.member_roles
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(format!("{}:{}", m.guild_id, m.user.id), who.roles.clone());
                for action in link.bot.on_member_changed(&m.guild_id.to_string(), &who, m.nick.as_deref()) {
                    link.spawn(m.guild_id, action);
                }
            }
            Event::GuildAuditLogEntryCreate(e) => {
                // anti-nuke (as in Good Boy 3): channel and role deletions, bans and kicks, counted per person
                use twilight_model::guild::audit_log::AuditLogEventType as A;
                let e = &e.0;
                let (Some(guild), Some(executor)) = (e.guild_id, e.user_id) else { continue };
                // power handed out: a role's permissions grew, a member got roles, or a bot was added
                let change = match e.action_type {
                    A::RoleUpdate => e.target_id.and_then(|role| {
                        e.changes.iter().find_map(|c| match c {
                            twilight_model::guild::audit_log::AuditLogChange::Permissions { new, old } => {
                                Some(gb_core::guard::PermChange::RolePerms {
                                    role: role.to_string(),
                                    old: old.map(|p| p.bits()).unwrap_or(0),
                                    new: new.map(|p| p.bits()).unwrap_or(0),
                                })
                            }
                            _ => None,
                        })
                    }),
                    A::MemberRoleUpdate => e.target_id.and_then(|user| {
                        let roles: Vec<String> = e
                            .changes
                            .iter()
                            .flat_map(|c| match c {
                                twilight_model::guild::audit_log::AuditLogChange::RoleAdded { new, .. } => {
                                    new.iter().map(|r| r.id.to_string()).collect()
                                }
                                _ => Vec::new(),
                            })
                            .collect();
                        (!roles.is_empty())
                            .then(|| gb_core::guard::PermChange::RoleGiven { user: user.to_string(), roles })
                    }),
                    A::BotAdd => e.target_id.map(|bot| gb_core::guard::PermChange::BotAdded { bot: bot.to_string() }),
                    _ => None,
                };
                if let Some(change) = change {
                    if executor == link.me {
                        continue;
                    }
                    let link = link.clone();
                    tokio::spawn(async move {
                        let g = guild.to_string();
                        let roles: Vec<String> = match link.http.guild_member(guild, executor).await {
                            Ok(r) => r
                                .model()
                                .await
                                .map(|m| m.roles.iter().map(|r| r.to_string()).collect())
                                .unwrap_or_default(),
                            Err(_) => Vec::new(),
                        };
                        for action in link.bot.on_perm_change(&g, &executor.to_string(), &roles, change, now_ms()) {
                            link.spawn(guild, action);
                        }
                    });
                    continue;
                }
                if !matches!(e.action_type, A::ChannelDelete | A::RoleDelete | A::MemberBanAdd | A::MemberKick) {
                    continue;
                }
                let link = link.clone();
                tokio::spawn(async move {
                    let g = guild.to_string();
                    let roles: Vec<(String, u64, bool)> = match link.http.guild_member(guild, executor).await {
                        Ok(r) => match r.model().await {
                            Ok(m) => m
                                .roles
                                .iter()
                                .map(|r| {
                                    let facts = link.bot.directory.role(&g, &r.to_string());
                                    (
                                        r.to_string(),
                                        facts.as_ref().map(|f| f.perms).unwrap_or(0),
                                        facts.as_ref().is_some_and(|f| f.managed),
                                    )
                                })
                                .collect(),
                            Err(_) => Vec::new(),
                        },
                        Err(_) => Vec::new(),
                    };
                    for action in
                        link.bot.on_destructive(&g, &executor.to_string(), &roles, &link.me.to_string(), now_ms())
                    {
                        link.spawn(guild, action);
                    }
                });
            }
            Event::VoiceServerUpdate(v) => link.voice.on_server(v.guild_id, v.endpoint.as_deref(), &v.token),
            Event::VoiceStateUpdate(v) => {
                let v = &v.0;
                let Some(guild) = v.guild_id else { continue };
                if v.user_id == link.me {
                    link.voice.on_my_state(guild, v.channel_id, &v.session_id);
                    link.bot.directory.set_voice(
                        &guild.to_string(),
                        &v.user_id.to_string(),
                        v.channel_id.map(|c| c.to_string()).as_deref(),
                    );
                    continue;
                }
                let user = v.member.as_ref().map(|m| &m.user);
                let who = Member {
                    id: v.user_id.to_string(),
                    name: v
                        .member
                        .as_ref()
                        .and_then(|m| m.nick.clone())
                        .or_else(|| user.and_then(|u| u.global_name.clone()))
                        .or_else(|| user.map(|u| u.name.clone()))
                        .unwrap_or_default(),
                    bot: user.is_some_and(|u| u.bot),
                    ..Default::default()
                };
                if let Some(c) = v.channel_id {
                    let category = link.places.lock().unwrap_or_else(|p| p.into_inner()).place(c).category;
                    let mut flagged = who.clone();
                    if let Some(m) = &v.member {
                        flagged.roles = m.roles.iter().map(|r| r.to_string()).collect();
                        flagged.bot = m.user.bot;
                    }
                    link.bot.directory.set_voice_flags(
                        &guild.to_string(),
                        gb_core::bot::VoiceFlags {
                            member: flagged,
                            muted: v.self_mute || v.mute,
                            deaf: v.self_deaf || v.deaf,
                            category,
                        },
                    );
                }
                for action in
                    link.bot.on_voice(&guild.to_string(), &who, v.channel_id.map(|c| c.to_string()).as_deref(), false)
                {
                    link.spawn(guild, action);
                }
            }
            Event::PresenceUpdate(p) => {
                let p = &p.0;
                let guild = p.guild_id;
                let user = match &p.user {
                    twilight_model::gateway::presence::UserOrId::User(u) => {
                        (u.id, u.bot, u.global_name.clone().unwrap_or_else(|| u.name.clone()))
                    }
                    twilight_model::gateway::presence::UserOrId::UserId { id } => (*id, false, String::new()),
                };
                if user.1 {
                    continue;
                }
                let now: Vec<String> = p
                    .activities
                    .iter()
                    .filter(|a| a.kind == twilight_model::gateway::presence::ActivityType::Playing)
                    .map(|a| a.name.clone())
                    .collect();
                let before = link
                    .playing
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(format!("{guild}:{}", user.0), now.clone())
                    .unwrap_or_default();
                let who = Member { id: user.0.to_string(), name: user.2, ..Default::default() };
                for action in link.bot.on_playing(&guild.to_string(), &who, &before, &now) {
                    link.spawn(guild, action);
                }
                // for Eclipse ID: the games, and the kind of app they are using (a PC or a phone; Discord does not say more)
                let mut platforms: Vec<&str> = Vec::new();
                if p.client_status.desktop.is_some() {
                    platforms.push("pc");
                }
                if p.client_status.mobile.is_some() {
                    platforms.push("mobile");
                }
                platforms.sort_unstable();
                platforms.dedup();
                let at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0);
                if !now.is_empty() {
                    link.bot.eid_presence(&guild.to_string(), &who.id, &now, &platforms, at);
                }
            }
            Event::InviteCreate(inv) => {
                link.bot.directory.add_own_invite(&inv.guild_id.to_string(), &inv.code);
                let mut all = link.invites.lock().unwrap_or_else(|p| p.into_inner());
                all.entry(inv.guild_id.get()).or_default().insert(
                    inv.code.clone(),
                    (inv.uses.into(), inv.inviter.as_ref().map(|u| u.id.to_string()), inv.max_uses),
                );
            }
            Event::InviteDelete(inv) => {
                // kept a moment: a join may still need it
                let (link, guild, code) = (link.clone(), inv.guild_id.get(), inv.code.clone());
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    if let Some(m) = link.invites.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&guild) {
                        m.remove(&code);
                    }
                });
            }
            Event::ReactionAdd(r) => {
                let Some(guild) = r.guild_id else { continue };
                if r.user_id == link.me || r.member.as_ref().is_some_and(|m| m.user.bot) {
                    continue;
                }
                for action in link.bot.on_reaction_at(
                    &guild.to_string(),
                    &r.channel_id.to_string(),
                    &r.message_id.to_string(),
                    &reaction_key(&r.emoji),
                    &r.user_id.to_string(),
                    true,
                ) {
                    link.spawn(guild, action);
                }
                // a little XP for reacting to someone else's message
                if let Some(m) = &r.member {
                    let who = Member {
                        id: m.user.id.to_string(),
                        name: m
                            .nick
                            .clone()
                            .or_else(|| m.user.global_name.clone())
                            .unwrap_or_else(|| m.user.name.clone()),
                        avatar: None,
                        roles: m.roles.iter().map(|x| x.to_string()).collect(),
                        bot: m.user.bot,
                        perms: 0,
                        joined_at: None,
                    };
                    let place = link.places.lock().unwrap_or_else(|p| p.into_inner()).place(r.channel_id);
                    let author = r.message_author_id.map(|a| a.to_string());
                    for action in link.bot.on_reaction_xp(&guild.to_string(), &who, author.as_deref(), &place, now_ms())
                    {
                        link.spawn(guild, action);
                    }
                }
            }
            Event::ReactionRemove(r) => {
                let Some(guild) = r.guild_id else { continue };
                if r.user_id == link.me {
                    continue;
                }
                for action in link.bot.on_reaction_at(
                    &guild.to_string(),
                    &r.channel_id.to_string(),
                    &r.message_id.to_string(),
                    &reaction_key(&r.emoji),
                    &r.user_id.to_string(),
                    false,
                ) {
                    link.spawn(guild, action);
                }
            }
            Event::ChannelCreate(c) => {
                link.places.lock().unwrap_or_else(|p| p.into_inner()).learn(&c);
                if let Some(g) = c.guild_id {
                    link.bot.directory.put_channel(&g.to_string(), named(&c));
                }
            }
            Event::ChannelUpdate(c) => {
                link.places.lock().unwrap_or_else(|p| p.into_inner()).learn(&c);
                if let Some(g) = c.guild_id {
                    link.bot.directory.put_channel(&g.to_string(), named(&c));
                }
            }
            Event::ChannelDelete(c) => {
                link.places.lock().unwrap_or_else(|p| p.into_inner()).forget(c.id);
                if let Some(g) = c.guild_id {
                    link.bot.directory.drop_channel(&g.to_string(), &c.id.to_string());
                    for action in link.bot.on_channel_gone(&g.to_string(), &c.id.to_string()) {
                        link.spawn(g, action);
                    }
                }
            }
            Event::ThreadCreate(c) => link.places.lock().unwrap_or_else(|p| p.into_inner()).learn(&c),
            Event::ThreadUpdate(c) => link.places.lock().unwrap_or_else(|p| p.into_inner()).learn(&c),
            Event::ThreadDelete(t) => link.places.lock().unwrap_or_else(|p| p.into_inner()).forget(t.id),
            Event::MessageCreate(m) if m.guild_id.is_none() => {
                // a DM: modmail (Good Boy 3 sends it to the staff of the server the member shares with the bot)
                if m.author.bot {
                    continue;
                }
                let who = Member {
                    id: m.author.id.to_string(),
                    name: m.author.global_name.clone().unwrap_or_else(|| m.author.name.clone()),
                    avatar: m
                        .author
                        .avatar
                        .map(|h| format!("https://cdn.discordapp.com/avatars/{}/{h}.png?size=128", m.author.id)),
                    ..Default::default()
                };
                let dm: PendingDm = (
                    who,
                    m.content.clone(),
                    m.attachments.iter().map(|a| (a.filename.clone(), a.url.clone(), a.size)).collect(),
                    m.channel_id.to_string(),
                    m.id.to_string(),
                    m.timestamp.as_micros() / 1000,
                );
                tokio::spawn(link.clone().modmail_dm(dm));
            }
            Event::MessageCreate(m) => {
                let Some(guild) = m.guild_id else { continue };
                let mut author = member_from(&m.author, m.member.as_ref(), guild);
                author.perms = link.bot.directory.power_of(&guild.to_string(), &author.id, &author.roles);
                if !author.roles.is_empty() {
                    link.member_roles
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(format!("{guild}:{}", author.id), author.roles.clone());
                }
                link.names.lock().unwrap_or_else(|p| p.into_inner()).learn(
                    guild.get(),
                    m.author.id.get(),
                    &author.name,
                );
                let ev = MessageEvent {
                    guild: guild.to_string(),
                    place: link.places.lock().unwrap_or_else(|p| p.into_inner()).place(m.channel_id),
                    author,
                    id: m.id.to_string(),
                    text: if m.content.is_empty() { card_texts(&m.components).join("\n") } else { m.content.clone() },
                    mentions: m.mentions.len() + m.mention_roles.len(),
                    mentioned: m
                        .mentions
                        .iter()
                        .map(|u| Member {
                            id: u.id.to_string(),
                            name: u.member.as_ref().and_then(|x| x.nick.clone()).unwrap_or_else(|| u.name.clone()),
                            bot: u.bot,
                            ..Default::default()
                        })
                        .collect(),
                    files: m.attachments.iter().map(|a| (a.filename.clone(), a.url.clone(), a.size)).collect(),
                    at_ms: m.timestamp.as_micros() / 1000,
                };
                // the rules run here, in order; talking to Discord happens on the side so one slow send holds nothing up
                let actions = link.bot.on_message(&ev, &mut |lo, hi| fastrand::i64(lo..=hi.max(lo)));
                for action in actions {
                    link.spawn(guild, action);
                }
                if let Some(e) = m.embeds.first() {
                    if let Some(t) = &e.title {
                        link.bot.on_embed(
                            &guild.to_string(),
                            &m.channel_id.to_string(),
                            &m.id.to_string(),
                            t,
                            e.url.as_deref(),
                        );
                    }
                }
            }
            Event::InteractionCreate(i) => {
                let link = link.clone();
                tokio::spawn(async move { link.on_interaction(&i).await });
            }
            _ => {}
        }
    }
    Ok(())
}

/// Whether a file name looks like a picture Discord can show.
fn is_picture_name(name: &str) -> bool {
    matches!(
        name.rsplit('.').next().map(str::to_ascii_lowercase).as_deref(),
        Some("png" | "gif" | "jpg" | "jpeg" | "webp")
    )
}

/// The card an action sends or changes, if it has one.
fn card_of(a: &mut Action) -> Option<&mut Card> {
    match a {
        Action::Send { card, .. }
        | Action::Post { card, .. }
        | Action::Edit { card, .. }
        | Action::EditOrPost { card, .. }
        | Action::FollowUp { card }
        | Action::Reply { card }
        | Action::Update { card }
        | Action::Dm { card, .. } => Some(card),
        _ => None,
    }
}
/// Whether a link is to a file uploaded to Discord (these links run out).
fn is_discord_upload(url: &str) -> bool {
    let rest = url.strip_prefix("https://").unwrap_or("");
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    matches!(host, "cdn.discordapp.com" | "media.discordapp.net")
        && (path.starts_with("attachments/") || path.starts_with("ephemeral-attachments/"))
}
/// When a link to a Discord upload runs out (seconds since 1970), from its `ex` part. None for other links.
fn link_ends(url: &str) -> Option<i64> {
    if !is_discord_upload(url) {
        return None;
    }
    let query = url.split_once('?')?.1;
    let ex = query.split('&').find_map(|p| p.strip_prefix("ex="))?;
    i64::from_str_radix(ex, 16).ok()
}
/// A Discord upload's link without the parts that change when it is made fresh.
fn link_key(url: &str) -> String {
    url.split('?').next().unwrap_or(url).replace("media.discordapp.net", "cdn.discordapp.com")
}
/// The file ending for a picture, from its first bytes. None when it isn't a PNG, JPG, GIF or WebP.
fn picture_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gb_core::{Area, ButtonStyle};

    #[test]
    fn uploads_are_told_apart_and_their_end_is_read() {
        let up = "https://cdn.discordapp.com/attachments/1/2/a.png?ex=6720f0a0&is=671f9f20&hm=ab";
        assert!(is_discord_upload(up));
        assert!(is_discord_upload("https://media.discordapp.net/ephemeral-attachments/1/2/a.png"));
        assert!(!is_discord_upload("https://cdn.discordapp.com/avatars/1/a.png"));
        assert!(!is_discord_upload("https://example.com/attachments/a.png"));
        assert!(!is_discord_upload("https://cdn.discordapp.com.evil.com/attachments/a.png"));
        assert_eq!(link_ends(up), Some(0x6720f0a0));
        assert_eq!(link_ends("https://example.com/a.png?ex=10"), None);
        assert_eq!(
            link_key("https://media.discordapp.net/attachments/1/2/a.png?ex=1&is=2"),
            link_key("https://cdn.discordapp.com/attachments/1/2/a.png?ex=3&is=4"),
        );
    }
    #[test]
    fn only_real_pictures_are_kept() {
        assert_eq!(picture_ext(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(picture_ext(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]), Some("jpg"));
        assert_eq!(picture_ext(b"GIF89a....."), Some("gif"));
        assert_eq!(picture_ext(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(picture_ext(b"<html>not a picture</html>"), None);
        assert_eq!(picture_ext(b"MZ\x90\0"), None);
        assert!(is_picture_name("Kai.PNG") && !is_picture_name("notes.txt"));
    }
    #[test]
    fn a_picture_box_is_an_upload_in_discord() {
        let o = Opt { name: "picture", about: "Upload their picture", takes: Takes::Picture, required: false };
        assert_eq!(option_json(&o)["type"], 11);
    }

    fn file(name: &str) -> gb_core::CardFile {
        gb_core::CardFile { name: name.into(), data: std::sync::Arc::from(vec![1u8, 2, 3]) }
    }
    #[test]
    fn a_picture_does_not_keep_a_private_message_from_going_but_an_export_does() {
        let mut c = Card::new(Area::Games).line("hi").private();
        assert!(!keeps_files(&c));
        c.files.push(file("board.PNG"));
        c.files.push(file("round.gif"));
        assert!(!keeps_files(&c), "pictures do not count");
        c.files.push(file("transcript.txt"));
        assert!(keeps_files(&c), "an export or transcript stays");
    }
    #[test]
    fn only_private_game_windows_get_a_close_button() {
        let has_close =
            |c: &Card| serde_json::to_string(&components(&with_close(c)).unwrap()).unwrap().contains("gbclose");
        assert!(has_close(&Card::new(Area::Games).line("your hand").private()));
        assert!(
            !has_close(&Card::new(Area::Games).line("the table")),
            "a message everyone can see is not closed by one player"
        );
        assert!(!has_close(&Card::new(Area::General).line("your balance").private()));
    }

    #[test]
    fn every_fishing_screen_a_new_player_meets_is_a_card_discord_accepts() {
        use gb_core::{Action, Bot, CommandEvent, Member, Place};
        let tmp = tempfile::tempdir().unwrap();
        let bot = Bot::new(gb_data::Store::create(tmp.path().join("eclipse.db")).unwrap());
        bot.on_server("700000000000000001", "Ghost Town");
        bot.db.get().set_module_enabled("700000000000000001", "money", true).unwrap();
        let kai = Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() };
        let ev = CommandEvent {
            guild: "700000000000000001".into(),
            place: Place::channel("800000000000000001"),
            member: kai,
            name: "fish".into(),
            at_ms: 1_800_000_000_000,
            ..Default::default()
        };
        let out = bot.on_command(&ev, &|_| None, &mut |lo, _| lo);
        let card = match out.first() {
            Some(Action::Reply { card }) | Some(Action::Send { card, .. }) => card.clone(),
            other => panic!("not a card: {other:?}"),
        };
        if let Err(e) = components(&card) {
            panic!("the /fish screen cannot be sent: {e}");
        }
    }
    #[test]
    fn the_cores_cards_are_layouts_discords_library_accepts() {
        let plain = Card::new(Area::General).title("XP leaderboard").line("🥇 Kai · Level 12");
        let with_picture = Card::new(Area::Games)
            .title("Kai reached level 12")
            .line("Rank 4")
            .picture(Some("https://cdn.discordapp.com/avatars/1/a.png".into()))
            .bar(180, 1000, "XP to level 13")
            .button("rank:1", "View rank", ButtonStyle::Plain);
        for card in [plain, with_picture.clone(), with_picture.clone().private()] {
            let parts = components(&card).unwrap();
            assert!(matches!(parts.as_slice(), [Component::Container(_)]), "one colored container");
        }
        let Component::Container(c) = &components(&with_picture).unwrap()[0] else { unreachable!() };
        assert!(matches!(c.components[0], Component::Section(_)), "text with the picture beside it");
        assert!(matches!(c.components[1], Component::Separator(_)), "a little space before the buttons");
        assert!(matches!(c.components[2], Component::ActionRow(_)));
        // parts and small print are split by lines Discord's library knows
        let parts = Card::new(Area::Music).title("Now playing").line("Song").line("---").line("Up next").line("-# 70%");
        let Component::Container(c) = &components(&parts).unwrap()[0] else { unreachable!() };
        assert_eq!(c.components.iter().filter(|p| matches!(p, Component::Separator(_))).count(), 2);
        assert_eq!(flags(&with_picture), MessageFlags::IS_COMPONENTS_V2);
        assert!(flags(&with_picture.private()).contains(MessageFlags::EPHEMERAL));
        // a card over Discord's limits is refused before anything is sent
        assert!(components(&Card::new(Area::General)).is_err());
    }
    #[test]
    fn the_bot_stays_inside_discords_command_limits() {
        // Discord allows 100 slash commands, and 5 right-click commands on members and 5 on messages: more and
        // the whole list is refused ("Could not register the commands")
        use twilight_model::application::command::CommandType as T;
        let list = commands();
        let count = |kind: T| list.iter().filter(|c| c.kind == kind).count();
        assert!(count(T::ChatInput) <= 100, "{} slash commands: fold some into groups", count(T::ChatInput));
        assert!(
            count(T::User) <= 5 && count(T::Message) <= 5,
            "{} member and {} message right-click commands",
            count(T::User),
            count(T::Message)
        );
    }
    #[test]
    fn no_command_has_more_parts_than_discord_allows() {
        // Discord refuses a command with more than 25 sub-commands or groups, and a group with more than 25 parts
        for (i, c) in commands().iter().enumerate() {
            let v = serde_json::to_value(c).unwrap();
            let opts = v["options"].as_array().cloned().unwrap_or_default();
            assert!(opts.len() <= 25, "command {i} ({}) has {} parts", c.name, opts.len());
            for o in opts {
                assert!(
                    o["options"].as_array().map_or(0, |a| a.len()) <= 25,
                    "group {} of {} is too big",
                    o["name"],
                    c.name
                );
            }
        }
    }
    #[test]
    fn popup_labels_fit_what_discord_allows() {
        // a 49-letter label (the Add music box) made Discord refuse the whole popup: "the bot couldn't respond"
        let long = "A link, a station's name, or a song to search for";
        let (short, rest) = fit_label(long);
        assert!(short.chars().count() <= 45 && short.ends_with('…'), "{short}");
        assert_eq!(rest.as_deref(), Some(long));
        assert_eq!(fit_label("Where"), ("Where".to_string(), None));
        let field = gb_core::Field {
            id: "x".into(),
            label: "Inactive members: members who never sent a message are listed after this many days in the server"
                .into(),
            ..Default::default()
        };
        let row = popup_field(&field);
        assert!(
            row["label"].as_str().unwrap().chars().count() <= 45
                && row["description"].as_str().unwrap().chars().count() <= 100
        );
        // every popup the music player opens
        let music = gb_core::music::add_form_label();
        assert!(music.chars().count() <= 45, "{music}");
    }
    #[test]
    fn every_commands_popup_is_one_discord_accepts() {
        // each command's popup, and one with every kind of box, as the response Discord's library builds
        let mut forms = Vec::new();
        for spec in gb_core::bot::commands() {
            let subs: Vec<Option<&str>> =
                if spec.subs.is_empty() { vec![None] } else { spec.subs.iter().map(|s| Some(s.name)).collect() };
            for sub in subs {
                if gb_core::forms::leaf_options(spec, sub).is_empty() {
                    continue;
                }
                if let Action::Form { id, title, fields } = gb_core::forms::popup(spec, sub, "1", 0, "-") {
                    forms.push((id, title, fields));
                }
            }
        }
        use gb_core::FieldKind as K;
        let every = [
            K::Text,
            K::Select(vec![("Yes".into(), "true".into())]),
            K::User { most: 1 },
            K::Role { most: 3 },
            K::Files { most: 10 },
        ];
        forms.push((
            "x".into(),
            "Every kind".into(),
            every
                .into_iter()
                .enumerate()
                .map(|(k, kind)| gb_core::Field {
                    id: format!("f{k}"),
                    label: format!("Box {k}"),
                    desc: Some("Help".into()),
                    kind,
                    required: k % 2 == 0,
                    max: 100,
                    ..Default::default()
                })
                .collect(),
        ));
        forms.push((
            "y".into(),
            "Channel".into(),
            vec![gb_core::Field {
                id: "c".into(),
                label: "Where".into(),
                kind: K::Channel(vec![0, 5]),
                value: Some("5".into()),
                ..Default::default()
            }],
        ));
        assert!(forms.len() > 20);
        for (id, title, fields) in forms {
            let rows: Vec<serde_json::Value> = fields.iter().map(popup_field).collect();
            let r: Result<InteractionResponse, _> = serde_json::from_value(
                json!({ "type": 9, "data": { "custom_id": id, "title": title, "components": rows } }),
            );
            let r = r.unwrap_or_else(|e| panic!("{title}: {e}"));
            let back = serde_json::to_value(&r).unwrap();
            assert_eq!(back["data"]["components"].as_array().unwrap().len(), fields.len(), "{title}");
            assert!(
                back["data"]["components"].as_array().unwrap().iter().all(|c| c["type"] == 18),
                "{title}: every box has its label"
            );
        }
    }
    #[tokio::test]
    async fn cards_posted_in_channels_pass_discords_checks() {
        use twilight_http::request::TryIntoRequest as _;
        // the ticket panel: a title, text and eight buttons, posted in a channel
        let mut panel = Card::new(Area::General).title("Need help?").line("Press the button that fits your problem.");
        for (k, c) in gb_core::ticketrules::CATEGORIES.iter().enumerate() {
            panel = panel.button(format!("ticket:open:{k}"), format!("{} {}", c.1, c.2), ButtonStyle::Plain);
        }
        let parts = components(&panel).unwrap();
        let http = Client::new("not-a-real-token".into());
        let channel: Id<ChannelMarker> = Id::new(1);
        // the style has to be set before the card is attached, or the library checks it by the old rules and refuses it
        assert!(http.create_message(channel).flags(flags(&panel)).components(&parts).try_into_request().is_ok());
        assert!(http.create_message(channel).components(&parts).flags(flags(&panel)).try_into_request().is_err());
        assert!(http
            .interaction(Id::new(1))
            .create_followup("token")
            .flags(flags(&panel.clone().private()))
            .components(&parts)
            .try_into_request()
            .is_ok());
        // a card with a file (a transcript): the file is shown in the card and sent with it
        let with_file = Card::new(Area::General)
            .title("Ticket #001 closed")
            .line("Transcript attached.")
            .file("ticket-001.txt", b"hello".to_vec());
        let parts = components(&with_file).unwrap();
        let Component::Container(c) = &parts[0] else { panic!() };
        assert!(c
            .components
            .iter()
            .any(|x| matches!(x, Component::File(f) if f.file.url == "attachment://ticket-001.txt")));
        assert!(http
            .create_message(channel)
            .flags(flags(&with_file))
            .components(&parts)
            .attachments(&files_of(&with_file))
            .try_into_request()
            .is_ok());
    }
    #[test]
    fn the_music_player_is_a_layout_discord_accepts() {
        let dir = std::env::temp_dir().join(format!("gb-player-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bot = Bot::new(gb_data::Store::create(dir.join("eclipse.db")).unwrap());
        let g = "700000000000000001";
        let music = gb_core::music::Music {
            db: &bot.db,
            settings: &bot.settings,
            dir: &bot.directory,
            players: &bot.players,
            slot: 0,
            from: 0,
            guild: g,
        };
        // empty, then playing with a cover picture, a long queue and every button
        components(&music.card(0)).unwrap();
        bot.players.with(g, |p| {
            let song = |n: usize| gb_core::music::Track {
                title: format!("Song number {n} with a fairly long title to fill the line"),
                artist: Some("Lo-Fi Ghost".into()),
                seconds: Some(187),
                source: "media".into(),
                page: Some("https://www.youtube.com/watch?v=abc".into()),
                site: Some("Youtube".into()),
                art: Some("https://i.ytimg.com/vi/abc/hqdefault.jpg".into()),
                by: "1".into(),
                uid: format!("u{n}"),
                ..Default::default()
            };
            p.now = Some(song(0));
            p.queue = (1..60).map(song).collect();
            p.started_ms = 0;
        });
        let parts = components(&music.card(60_000)).unwrap();
        let Component::Container(c) = &parts[0] else { panic!("one container") };
        let buttons: usize =
            c.components.iter().map(|x| if let Component::ActionRow(r) = x { r.components.len() } else { 0 }).sum();
        // and the menu with the rest: one row of five buttons plus one row with the menu
        let menus = c
            .components
            .iter()
            .filter(|x| matches!(x, Component::ActionRow(r) if r.components.iter().any(|y| matches!(y, Component::SelectMenu(_)))))
            .count();
        assert_eq!((buttons, menus), (6, 1), "back, pause, skip, stop, add a song, and the menu");
        let _ = std::fs::remove_dir_all(dir);
    }
    fn names_all(list: &[Command]) -> Vec<String> {
        list.iter().map(|c| c.name.clone()).collect()
    }
    #[test]
    fn the_commands_are_ones_discord_accepts() {
        let list = commands();
        let names: Vec<&str> = list.iter().map(|c| c.name.as_str()).collect();
        for n in [
            "rank",
            "leaderboard",
            "balance",
            "daily",
            "help",
            "music",
            "mod",
            "money",
            "games",
            "staff",
            "server",
            "Warn member",
            "Translate",
            "Quote Image",
        ] {
            assert!(names.contains(&n), "/{n} is missing: {names:?}");
        }
        assert_eq!(
            list.iter().find(|c| c.name == "Warn member").map(|c| c.kind),
            Some(twilight_model::application::command::CommandType::User),
            "right-click a member > Apps > Warn member"
        );
        assert_eq!(
            list.last().map(|c| c.kind),
            Some(twilight_model::application::command::CommandType::Message),
            "right-click a message > Apps > Translate"
        );
        use twilight_model::application::command::CommandOptionType as K;
        // /rank and /help run straight away; their optional box is right there in the command bar
        let rank = list.iter().find(|c| c.name == "rank").unwrap();
        assert!(rank.options.len() == 1 && rank.options[0].kind == K::User && rank.options[0].required != Some(true));
        // a group's parts are real sub-commands: /mod ban, /server backup create
        let part = |c: &str, p: &str| {
            list.iter().find(|x| x.name == c).and_then(|x| x.options.iter().find(|o| o.name == p).cloned())
        };
        assert_eq!(part("mod", "ban").map(|o| o.kind), Some(K::SubCommand));
        let backup = part("staff", "backup").expect("/staff backup");
        assert!(
            backup.kind == K::SubCommandGroup
                && backup.options.as_ref().unwrap().iter().any(|o| o.name == "create" && o.kind == K::SubCommand)
        );
        // a box that must be filled in never reaches Discord: it is asked in the command's popup (as in Good Boy 3)
        fn no_required(o: &twilight_model::application::command::CommandOption) -> bool {
            o.required != Some(true) && o.options.as_deref().unwrap_or_default().iter().all(no_required)
        }
        assert!(list.iter().all(|c| c.options.iter().all(no_required)));
        // Discord refuses a command whose names, descriptions and choices add up to more than 8,000 characters
        fn size(v: &serde_json::Value) -> usize {
            let own =
                ["name", "description"].iter().map(|k| v[k].as_str().map_or(0, |s| s.chars().count())).sum::<usize>();
            let choices = v["choices"].as_array().map_or(0, |l| {
                l.iter()
                    .map(|c| {
                        c["name"].as_str().map_or(0, |s| s.chars().count())
                            + c["value"].as_str().map_or(0, |s| s.chars().count())
                    })
                    .sum()
            });
            own + choices + v["options"].as_array().map_or(0, |l| l.iter().map(size).sum())
        }
        for c in &list {
            let n = size(&serde_json::to_value(c).unwrap());
            assert!(n <= 8000, "/{} is {n} characters", c.name);
        }
        // /staff ticket: its own groups are typed with a dash (Discord allows no third level)
        let ticket = part("staff", "ticket").expect("/staff ticket");
        let names: Vec<&str> = ticket.options.as_ref().unwrap().iter().map(|x| x.name.as_str()).collect();
        assert!(names.contains(&"close") && names.contains(&"type-add") && names.contains(&"watch-add"), "{names:?}");
        assert!(!names_all(&list).contains(&"Quote Image (Color)".to_string()), "one quote command, the color one");
        for c in &list {
            // Discord context-menu commands (user/message) require an empty description.
            if c.kind != twilight_model::application::command::CommandType::ChatInput {
                assert!(c.description.is_empty(), "context-menu command {} must have an empty description", c.name);
                continue;
            }
            let valid = |s: &str| (1..=100).contains(&s.chars().count());
            assert!(valid(&c.description), "command {} has invalid description {:?}", c.name, c.description);
            for o in &c.options {
                assert!(
                    valid(&o.description),
                    "option {} of {} has invalid description {:?}",
                    o.name,
                    c.name,
                    o.description
                );
                for child in o.options.as_deref().unwrap_or_default() {
                    assert!(
                        valid(&child.description),
                        "subcommand {} of {} has invalid description {:?}",
                        child.name,
                        c.name,
                        child.description
                    );
                }
            }
        }
        assert_eq!(discord_description("", "Run /test"), "Run /test");
        assert_eq!(discord_description("  ", "Fallback"), "Fallback");
        assert_eq!(discord_description(&"x".repeat(120), "Fallback").chars().count(), 100);
    }
    #[test]
    fn a_thread_counts_as_its_channel_and_category() {
        let mut p = Places::default();
        p.0.insert(10, (Some(1), false)); // channel 10 in category 1
        p.0.insert(20, (Some(10), true)); // thread 20 in channel 10
        assert_eq!(p.place(Id::new(10)), Place { channel: "10".into(), thread_of: None, category: Some("1".into()) });
        assert_eq!(
            p.place(Id::new(20)),
            Place { channel: "20".into(), thread_of: Some("10".into()), category: Some("1".into()) }
        );
        assert_eq!(p.place(Id::new(99)), Place::channel("99"));
    }
}
