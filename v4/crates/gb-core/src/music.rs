//! Music: a player card with buttons, a queue, playlists and lyrics. The rules live here; the sound itself is
//! played by the Discord layer, which this module tells what to do (`Action::Music`) and which reports back when
//! a song starts, ends or fails, and what a search found.
//!
//! Settings and playlists are Good Boy 3's (module `music`, playlists under `pl:<id>`), so they carry over.
//! Sources: links straight to an audio file and the server's radio stations always work. Links from YouTube,
//! SoundCloud and similar sites, and searching by name, only work once the bot's owner turns on media links in a
//! server, because those sites' terms forbid it; the owner sees that warning first.

use crate::bot::{CommandSpec, Directory, Opt, Sub, Takes};
use crate::settings::Fallback;
use crate::store::Data;
use crate::{
    Action, Area, ButtonEvent, ButtonStyle, Card, CommandEvent, Db, Def, Field, FormEvent, Kind, Member, Select,
    Settings,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

/// The Add music box's label. Discord allows 45 characters.
const ADD_LABEL: &str = "A link, a station or a song to search";
/// For the check that it fits.
pub fn add_form_label() -> &'static str {
    ADD_LABEL
}
pub const MODULE: &str = "music";
#[rustfmt::skip]
pub static SETTINGS: &[Def] = &[
    Def { key: "volume", label: "Volume", kind: Kind::Number { min: 0, max: 100 }, default: Fallback::Int(70) },
    Def {
        key: "djRole",
        label: "DJ role: can skip and stop anyone's songs",
        kind: Kind::Role,
        default: Fallback::None,
    },
    Def {
        key: "maxQueue",
        label: "Most songs in the queue",
        kind: Kind::Number { min: 5, max: 200 },
        default: Fallback::Int(50),
    },
    Def {
        key: "maxPerMember",
        label: "Most songs one member can queue",
        kind: Kind::Number { min: 1, max: 50 },
        default: Fallback::Int(10),
    },
    Def {
        key: "autoplay",
        label: "Autoplay when the queue runs out",
        kind: Kind::Toggle,
        default: Fallback::Bool(false),
    },
    Def {
        key: "idleMinutes",
        label: "Leave voice after this many minutes with nothing playing",
        kind: Kind::Number { min: 1, max: 60 },
        default: Fallback::Int(5),
    },
    Def {
        key: "smooth",
        label: "Download each song before it plays",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "stations",
        label: "Radio stations",
        kind: Kind::List,
        default: Fallback::None,
    },
    Def {
        key: "filter",
        label: "Sound filter",
        kind: Kind::Select(&["off", "bassboost", "nightcore", "slowed"]),
        default: Fallback::Str("off"),
    },
    Def {
        key: "eq",
        label: "Sound style",
        kind: Kind::Select(&["flat", "bass", "vocal", "treble", "party", "night"]),
        default: Fallback::Str("flat"),
    },
    Def {
        key: "crossfade",
        label: "Blend each song into the next (seconds)",
        kind: Kind::Number { min: 0, max: 12 },
        default: Fallback::Int(0),
    },
    Def {
        key: "evenLoudness",
        label: "Even out loud and quiet songs",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "stay",
        label: "Stay in voice when nothing is playing",
        kind: Kind::Toggle,
        default: Fallback::Bool(false),
    },
    Def {
        key: "voteSkip",
        label: "Vote skip",
        kind: Kind::Toggle,
        default: Fallback::Bool(false),
    },
    Def {
        key: "voteSkipPercent",
        label: "Share of the people in voice that must vote to skip",
        kind: Kind::Number { min: 10, max: 100 },
        default: Fallback::Int(50),
    },
    Def {
        key: "requestChannel",
        label: "Song request channel",
        kind: Kind::Channel,
        default: Fallback::None,
    },
    Def {
        key: "resumeAfterRestart",
        label: "Carry on playing after a restart",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
    Def {
        key: "allowUploads",
        label: "Members can upload songs to play",
        kind: Kind::Toggle,
        default: Fallback::Bool(true),
    },
];
const QUERY: Opt = Opt {
    name: "song",
    about: "A link, a radio station's name, or a song to search for",
    takes: Takes::Text,
    required: true,
};
/// `/music play`: a song to look up, or a song file to upload (either one).
const PLAY_SONG: Opt = Opt {
    name: "song",
    about: "A link, a radio station's name, or a song to search for",
    takes: Takes::Text,
    required: false,
};
const PLAY_FILE: Opt = Opt {
    name: "file",
    about: "Or upload a song of your own (MP3, OGG, WAV, FLAC or M4A, up to 25 MB)",
    takes: Takes::Upload,
    required: false,
};
/// The biggest song file a member can upload.
pub const MAX_UPLOAD_BYTES: u64 = 25 * 1024 * 1024;
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "music",
    about: "Music in voice: the player, the queue, playlists and lyrics",
    module: MODULE,
    options: &[],
    subs: &[
        Sub { name: "player", about: "Post the music player in this channel", options: &[] },
        Sub {
            name: "play",
            about: "Add a song to the queue, or upload your own (you need to be in a voice channel)",
            options: &[PLAY_SONG, PLAY_FILE],
        },
        Sub { name: "queue", about: "What's playing and what's next", options: &[] },
        Sub { name: "skip", about: "Skip the song that's playing", options: &[] },
        Sub { name: "voteskip", about: "Vote to skip the song that's playing", options: &[] },
        Sub { name: "stop", about: "Stop the music and clear the queue", options: &[] },
        Sub {
            name: "sound filter",
            about: "Change how songs sound (bass boost, nightcore, slowed) from the next song on",
            options: &[Opt {
                name: "filter",
                about: "Which sound",
                takes: Takes::Choice(&[
                    ("Off", "off"),
                    ("Bass boost", "bassboost"),
                    ("Nightcore (faster, higher)", "nightcore"),
                    ("Slowed (slower, lower)", "slowed"),
                ]),
                required: true,
            }],
        },
        Sub {
            name: "sound volume",
            about: "Set the volume",
            options: &[Opt {
                name: "percent",
                about: "0 to 100",
                takes: Takes::Whole { min: 0, max: 100 },
                required: true,
            }],
        },
        Sub { name: "lyrics", about: "The words to the song that's playing", options: &[] },
        Sub { name: "playlist list", about: "The server's playlists: play one, or change your own", options: &[] },
        Sub {
            name: "playlist new",
            about: "Make a playlist of your own",
            options: &[Opt { name: "name", about: "The playlist's name", takes: Takes::Text, required: true }],
        },
        Sub {
            name: "playlist add",
            about: "Add a song to one of your playlists (leave it empty for the song that's playing)",
            options: &[Opt {
                name: "song",
                about: "A link or a song to search for (empty = the song that's playing)",
                takes: Takes::Text,
                required: false,
            }],
        },
        Sub {
            name: "playlist save",
            about: "Save the queue as a new playlist",
            options: &[Opt { name: "name", about: "The playlist's name", takes: Takes::Text, required: true }],
        },
        Sub { name: "pause", about: "Pause the song, or carry on if it's paused", options: &[] },
        Sub { name: "resume", about: "Carry on with the song", options: &[] },
        Sub { name: "now", about: "What's playing, with the player's buttons (only you see it)", options: &[] },
        Sub { name: "playnext", about: "Add a song to the front of the queue", options: &[QUERY] },
        Sub {
            name: "remove",
            about: "Take a song out of the queue",
            options: &[Opt {
                name: "position",
                about: "Its place in the queue (see /music queue)",
                takes: Takes::Whole { min: 1, max: 200 },
                required: true,
            }],
        },
        Sub { name: "clear", about: "Empty the queue (the song playing carries on)", options: &[] },
        Sub {
            name: "shuffle",
            about: "Turn shuffle on or off (it mixes up the queue and keeps it mixed)",
            options: &[],
        },
        Sub {
            name: "repeat",
            about: "Repeat one song, the whole queue, or nothing",
            options: &[Opt {
                name: "mode",
                about: "What to repeat (empty = the next one in the cycle)",
                takes: Takes::Choice(&[("off", "off"), ("this song", "one"), ("the whole queue", "all")]),
                required: false,
            }],
        },
        Sub {
            name: "skipto",
            about: "Jump to a song in the queue",
            options: &[Opt {
                name: "position",
                about: "Its place in the queue",
                takes: Takes::Whole { min: 1, max: 200 },
                required: true,
            }],
        },
        Sub {
            name: "seek",
            about: "Jump to a time in the song, or forward or back",
            options: &[Opt {
                name: "time",
                about: "A time like 1:30, or +10 to skip ahead and -10 to go back",
                takes: Takes::Text,
                required: true,
            }],
        },
        Sub {
            name: "forward",
            about: "Skip ahead in the song",
            options: &[Opt {
                name: "seconds",
                about: "How far (default 10)",
                takes: Takes::Whole { min: 1, max: 3600 },
                required: false,
            }],
        },
        Sub {
            name: "rewind",
            about: "Go back in the song",
            options: &[Opt {
                name: "seconds",
                about: "How far (default 10)",
                takes: Takes::Whole { min: 1, max: 3600 },
                required: false,
            }],
        },
        Sub { name: "voice join", about: "Bring the bot to your voice channel", options: &[] },
        Sub {
            name: "voice move",
            about: "Move the bot to another voice channel (the music keeps playing)",
            options: &[Opt {
                name: "channel",
                about: "The voice channel (empty = the one you're in)",
                takes: Takes::AnyChannel,
                required: false,
            }],
        },
        Sub {
            name: "voice stay",
            about: "Stay in voice even when nothing is playing (24/7)",
            options: &[Opt {
                name: "on",
                about: "Stay (yes) or leave when idle (no)",
                takes: Takes::YesNo,
                required: true,
            }],
        },
        Sub { name: "grab", about: "Send yourself the song that's playing", options: &[] },
        Sub { name: "favorite add", about: "Save the song that's playing to your favorites", options: &[] },
        Sub { name: "favorite list", about: "Your saved songs, and which number plays which", options: &[] },
        Sub {
            name: "favorite play",
            about: "Queue one of your saved songs",
            options: &[Opt {
                name: "number",
                about: "Its number in /music favorite list",
                takes: Takes::Whole { min: 1, max: 50 },
                required: true,
            }],
        },
        Sub {
            name: "favorite remove",
            about: "Take a song off your favorites",
            options: &[Opt {
                name: "number",
                about: "Its number in /music favorite list",
                takes: Takes::Whole { min: 1, max: 50 },
                required: true,
            }],
        },
        Sub { name: "voice bots", about: "The music bots this server can use", options: &[] },
    ],
}];
pub const AUDIO_EXT: &[&str] = &["mp3", "ogg", "oga", "opus", "wav", "flac", "m4a", "aac", "webm"];
#[path = "musicdash.rs"]
mod dash;
const MAX_PLAYLISTS: usize = 50;
/// Playlists one member can make (staff can make more).
const MAX_OWN_PLAYLISTS: usize = 10;
/// Uploaded songs one server's playlists can keep (each up to 25 MB).
const MAX_KEPT_UPLOADS: usize = 50;
/// How many times a dropped radio stream is picked up again before the player gives up on it.
const RADIO_RETRIES: u8 = 6;
const MAX_PLAYLIST_SONGS: usize = 300;
const MANAGE_CHANNELS: u64 = 1 << 4;

/// One song, in the shape Good Boy 3's playlists keep it (plus who queued it, while it is in a queue).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<i64>,
    /// "link" (an audio file), "media" (a site, through yt-dlp) or "radio".
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub art: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub uid: String,
}
impl Track {
    /// What a playlist keeps: enough to find it again, not who queued it.
    pub fn savable(&self) -> Option<Value> {
        if self.url.is_none() && self.page.is_none() && self.search.is_none() {
            return None;
        }
        let mut t = self.clone();
        t.by.clear();
        t.uid.clear();
        serde_json::to_value(t).ok()
    }
    /// The song's cover picture, when there is one Discord can show. A YouTube song always uses YouTube's own
    /// always-there cover (songs saved before this used one that many videos don't have).
    pub fn cover(&self) -> Option<String> {
        let yt = self
            .page
            .as_deref()
            .and_then(youtube_id)
            .filter(|_| self.art.as_deref().is_none_or(|a| a.contains("ytimg.com")));
        match yt {
            Some(id) => safe_art(&format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
            None => self.art.as_deref().and_then(safe_art),
        }
    }
    fn label(&self) -> String {
        match &self.artist {
            Some(a) if !a.is_empty() => format!("**{}** · {}", short(&self.title, 80), short(a, 50)),
            _ => format!("**{}**", short(&self.title, 100)),
        }
    }
}

/// What the Discord layer tells the music module.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Started(String),
    Ended(String),
    Failed(String, String),
    /// The bot is no longer in voice (someone disconnected it, or the connection was lost): the player starts over.
    Left,
    /// The bot was moved to another voice channel (by a moderator, or by `/music move`).
    Moved(String),
    /// While getting a song ready, its page and cover were found (a song found by searching, or one queued before
    /// covers were kept): the player shows the cover from now on.
    Found {
        uid: String,
        page: Option<String>,
        art: Option<String>,
    },
    /// A spoken message ended, or could not be said (text-to-speech).
    TtsEnded(u64),
    TtsFailed(u64, String),
}
/// How the music sounds (the server's settings).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sound {
    /// flat, bass, vocal, treble, party or night
    pub eq: String,
    /// Seconds each song blends into the next (0 = none).
    pub crossfade: u8,
    /// Loud and quiet songs are evened out.
    pub even: bool,
}
/// What the music module asks the Discord layer to do.
#[derive(Debug, Clone, PartialEq)]
pub enum MusicCmd {
    /// Look a song up (a link, or a search); the answer comes back to `found`.
    Resolve {
        query: String,
        by: String,
        voice: String,
    },
    /// Join this voice channel if needed, and play the song (downloading it first when `smooth`).
    Play {
        voice: String,
        track: Box<Track>,
        volume: u8,
        smooth: bool,
        filter: String,
        sound: Sound,
    },
    /// Get this song ready to follow the one playing, so it starts with no gap (or blends in). `None` forgets the
    /// one got ready before.
    Preload {
        track: Option<Box<Track>>,
        /// The songs after it (up to 2), downloaded ahead too when sound is smooth, so they start at once later.
        later: Vec<Track>,
        smooth: bool,
        filter: String,
    },
    Pause,
    Resume,
    /// Jump to this many seconds into the song.
    Seek(u64),
    /// Join a voice channel and wait there.
    Join {
        voice: String,
    },
    /// Go to another voice channel and keep playing.
    Move {
        voice: String,
    },
    /// Stop the song that is playing (the next one is asked for separately).
    Stop,
    Volume(u8),
    Leave,
    /// Find the words to a song; they are sent to the person who asked.
    Lyrics {
        title: String,
        artist: Option<String>,
    },
    /// Get yt-dlp, the free program that reads music sites, into the bot's tools folder.
    GetTools,
}

#[derive(Debug, Default)]
pub struct Player {
    pub queue: Vec<Track>,
    pub now: Option<Track>,
    pub started_ms: i64,
    pub paused_at: Option<i64>,
    pub paused_ms: i64,
    pub repeat: &'static str,
    pub history: Vec<Track>,
    pub voice: Option<String>,
    pub idle_since: Option<i64>,
    pub loading: bool,
    /// Votes to skip the song that began at this time (they start over with the next song).
    pub votes: (i64, Vec<String>),
    /// How many times a dropped radio stream has been picked up again since it last played properly.
    pub radio_tries: u8,
    /// After a restart: where in the first song to carry on from, once it has started (seconds).
    pub resume_at: Option<u64>,
    /// When the queue was last written down, so it can carry on after a restart.
    pub saved_ms: i64,
    /// The songs the voice layer was asked to get ready next (their uids, the next song first).
    pub preloaded: Option<String>,
    /// Shuffle is on: the queue is kept mixed up, and songs added later go in at random places.
    pub shuffle: bool,
}
/// Every server's player, in memory.
#[derive(Default)]
pub struct Players(Mutex<HashMap<String, Player>>);
impl Players {
    pub fn with<T>(&self, guild: &str, f: impl FnOnce(&mut Player) -> T) -> T {
        let mut all = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let p = all.entry(guild.to_string()).or_insert_with(|| Player { repeat: "off", ..Default::default() });
        f(p)
    }
    pub fn guilds(&self) -> Vec<String> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).keys().cloned().collect()
    }
}

fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max.saturating_sub(1)).collect::<String>())
    }
}
fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::Music).line(text).private() }]
}
/// "3:07"
pub fn clock(sec: i64) -> String {
    if sec <= 0 {
        "live".into()
    } else {
        format!("{}:{:02}", sec / 60, sec % 60)
    }
}
/// The radio stations from the setting's lines, "Name | https://stream". Bad lines are skipped.
pub fn stations(lines: &[String]) -> Vec<(String, String)> {
    lines
        .iter()
        .filter_map(|l| {
            let (name, url) = l.split_once('|')?;
            let (name, url) = (name.trim(), url.trim());
            let ok = !name.is_empty()
                && (url.starts_with("https://") || url.starts_with("http://"))
                && !url.contains(char::is_whitespace);
            ok.then(|| (short(name, 80), url.to_string()))
        })
        .take(25)
        .collect()
}
/// A link straight to an audio file.
pub fn audio_file_link(q: &str) -> bool {
    let q = q.trim();
    (q.starts_with("https://") || q.starts_with("http://")) && !q.contains(char::is_whitespace) && {
        let path = q.split(['?', '#']).next().unwrap_or("");
        path.rsplit('.').next().is_some_and(|ext| AUDIO_EXT.contains(&ext.to_lowercase().as_str()))
    }
}
/// The song that will play after the current one, when that can be known now (not for radio, autoplay's pick, or
/// before the current song has started).
fn upcoming(p: &Player) -> Option<Track> {
    let now = p.now.as_ref()?;
    if p.loading || now.source == "radio" {
        return None;
    }
    let next = match p.repeat {
        "one" => Some(now.clone()),
        "all" => p.queue.first().cloned().or_else(|| Some(now.clone())),
        _ => p.queue.first().cloned(),
    }?;
    (next.source != "radio").then_some(next)
}
/// Next in the repeat cycle.
pub fn next_repeat(r: &str) -> &'static str {
    match r {
        "off" => "one",
        "one" => "all",
        _ => "off",
    }
}

/// The popup that asks for a song, for the bot whose button id prefix is in `id`.
fn add_form(id: String, title: &str, uploads: bool) -> Action {
    let mut fields = vec![Field {
        id: "song".into(),
        label: ADD_LABEL.into(),
        long: false,
        required: !uploads,
        max: 300,
        placeholder: Some("e.g. never gonna give you up".into()),
        ..Default::default()
    }];
    if uploads {
        fields.push(Field {
            id: "file".into(),
            label: "Or upload a song of your own".into(),
            desc: Some("MP3, OGG, WAV, FLAC or M4A, up to 25 MB".into()),
            kind: crate::FieldKind::Files { most: 1 },
            required: false,
            ..Default::default()
        });
    }
    Action::Form { id, title: title.into(), fields }
}
/// The player's Add pop-up's boxes, for tests.
pub fn add_form_for_test(bot: &crate::Bot, guild: &str) -> Vec<Field> {
    let uploads = bot.settings.bool(guild, MODULE, "allowUploads");
    match add_form("mu:add".into(), "Add music", uploads) {
        Action::Form { fields, .. } => fields,
        _ => Vec::new(),
    }
}
/// What a bot's player is called in memory: the server's id, with `~N` on a helper bot.
pub fn slot_key(guild: &str, slot: usize) -> String {
    if slot == 0 {
        guild.to_string()
    } else {
        format!("{guild}~{slot}")
    }
}
/// Splits a player's name back into the server and the bot.
pub fn split_key(key: &str) -> (&str, usize) {
    match key.split_once('~') {
        Some((g, n)) => (g, n.parse().unwrap_or(0)),
        None => (key, 0),
    }
}
/// The "~N" in a button id's kind (`mu~2`), as a bot number.
pub fn slot_of_kind(kind: &str) -> usize {
    kind.split_once('~').and_then(|(_, n)| n.parse().ok()).unwrap_or(0)
}

pub struct Music<'a> {
    pub db: &'a Db,
    pub settings: &'a Settings,
    pub dir: &'a Directory,
    pub players: &'a Players,
    pub guild: &'a str,
    /// Which of the server's music bots this is: 0 is the main bot, 1 and up are helper bots.
    pub slot: usize,
    /// The bot whose player message was pressed. With one player for every music bot, a press on the main player
    /// can be meant for a helper bot (the one in the presser's call), but the pressed message keeps showing the main card.
    pub from: usize,
}

/// Which music bot a press or a command is meant for. There is one player for all of a server's music bots, so the
/// bot reads who pressed: the bot already in their voice channel; when they want music and no bot is there, a free
/// bot (or one sitting idle) is sent to them. Otherwise the bot that was pressed.
pub fn route(dir: &Directory, players: &Players, guild: &str, member: &str, pressed: usize, starting: bool) -> usize {
    let Some(mine) = dir.voice_of(guild, member) else { return pressed };
    let slots = dir.slots(guild);
    let state =
        |s: usize| players.with(&slot_key(guild, s), |p| (p.voice.clone(), p.now.is_some() || !p.queue.is_empty()));
    if let Some(s) = slots.iter().copied().find(|s| state(*s).0.as_deref() == Some(mine.as_str())) {
        return s;
    }
    if !starting {
        return pressed;
    }
    // a bot in no call first (the pressed one if it is free), then one sitting in a call with nothing to play
    let order: Vec<usize> = std::iter::once(pressed)
        .filter(|s| slots.contains(s))
        .chain(slots.iter().copied().filter(|s| *s != pressed))
        .collect();
    order
        .iter()
        .copied()
        .find(|s| {
            let (v, busy) = state(*s);
            v.is_none() && !busy
        })
        .or_else(|| order.iter().copied().find(|s| !state(*s).1))
        .unwrap_or(pressed)
}
/// The presses and commands that start music (and so may send a free bot to the person).
pub fn starts_music(what: &str) -> bool {
    matches!(
        what,
        "add"
            | "start"
            | "play"
            | "playnext"
            | "pl"
            | "playlists"
            | "playlist list"
            | "lists"
            | "favorite play"
            | "voice join"
    ) || ["pls:", "plall:", "plshuf:"].iter().any(|p| what.starts_with(p))
}
/// Songs shown at once in a playlist's song picker (Discord allows 25 choices in one dropdown).
const PICK_PAGE: usize = 25;
impl Music<'_> {
    fn data(&self) -> Data<'_> {
        Data { db: self.db, guild: self.guild, module: MODULE }
    }
    /// What this bot's player is called in memory.
    fn key(&self) -> String {
        slot_key(self.guild, self.slot)
    }
    /// A saved value's name: helper bots keep their own player message.
    fn dk(&self, name: &str) -> String {
        if self.slot == 0 {
            name.to_string()
        } else {
            format!("{name}~{}", self.slot)
        }
    }
    /// A button's id on this bot's player: `mu:skip`, or `mu~2:skip` on a helper.
    fn mu(&self, what: &str) -> String {
        if self.slot == 0 {
            format!("mu:{what}")
        } else {
            format!("mu~{}:{what}", self.slot)
        }
    }
    fn music(&self, cmd: MusicCmd) -> Action {
        Action::Music { cmd, slot: self.slot }
    }
    fn volume(&self) -> u8 {
        self.settings.int(self.guild, MODULE, "volume").clamp(0, 100) as u8
    }
    fn filter(&self) -> String {
        self.settings
            .text(self.guild, MODULE, "filter")
            .filter(|f| matches!(f.as_str(), "bassboost" | "nightcore" | "slowed"))
            .unwrap_or_else(|| "off".into())
    }
    fn sound(&self) -> Sound {
        Sound {
            eq: self.settings.text(self.guild, MODULE, "eq").unwrap_or_else(|| "flat".into()),
            crossfade: self.settings.int(self.guild, MODULE, "crossfade").clamp(0, 12) as u8,
            even: self.settings.bool(self.guild, MODULE, "evenLoudness"),
        }
    }
    /// Asks the voice layer to get the song after this one ready, when that has changed (a song was added, removed,
    /// moved or shuffled, or repeat was changed).
    fn plan_next(&self) -> Option<Action> {
        let smooth = self.smooth();
        let (want, later) = self.players.with(&self.key(), |p| {
            let upcoming = upcoming(p);
            // the two after it, downloaded ahead with smooth sound, when the queue simply goes on (not when one
            // song repeats)
            let later: Vec<Track> = match (&upcoming, p.repeat) {
                (Some(_), "off" | "all") if smooth => {
                    p.queue.iter().skip(1).filter(|t| t.source != "radio").take(2).cloned().collect()
                }
                _ => Vec::new(),
            };
            let sig = upcoming
                .as_ref()
                .map(|t| std::iter::once(t).chain(later.iter()).map(|t| t.uid.as_str()).collect::<Vec<_>>().join(" "));
            if sig == p.preloaded || p.voice.is_none() || (p.now.is_none() && p.preloaded.is_none()) {
                return None;
            }
            p.preloaded = sig;
            Some((upcoming, later))
        })?;
        Some(self.music(MusicCmd::Preload { track: want.map(Box::new), later, smooth, filter: self.filter() }))
    }
    fn smooth(&self) -> bool {
        self.settings.bool(self.guild, MODULE, "smooth")
    }
    pub fn media_on(&self) -> bool {
        self.data().get("mediaLinks").is_some_and(|m| m["on"] == true)
    }
    /// Who may skip or stop: whoever added the song, the DJ role, anyone with Manage Channels, or anyone alone with the bot.
    fn can_control(&self, m: &Member, track: Option<&Track>) -> bool {
        let privileged = self.settings.text(self.guild, MODULE, "djRole").is_some_and(|r| m.roles.contains(&r))
            || m.perms & (MANAGE_CHANNELS | crate::perms::ADMINISTRATOR) != 0;
        if privileged {
            return true;
        }
        // a player belongs to the people in its call: someone listening in another call has their own player
        if self.elsewhere(m) {
            return false;
        }
        let listeners = self
            .players
            .with(&self.key(), |p| p.voice.clone())
            .map(|v| self.dir.in_voice(self.guild, &v).len())
            .unwrap_or(0);
        listeners <= 1 || track.is_some_and(|t| t.by == m.id)
    }

    /// The player card: what's playing, how far in, what's next, and the buttons.
    pub fn card(&self, now_ms: i64) -> Card {
        let vol = self.volume();
        let media = self.media_on();
        // the main player is the only one people need: it also lists what the other music bots are playing, and where
        let others: Vec<String> = if self.slot == 0 {
            self.dir
                .slots(self.guild)
                .into_iter()
                .filter(|s| *s != 0)
                .filter_map(|s| {
                    self.players.with(&slot_key(self.guild, s), |p| match (&p.voice, &p.now) {
                        (Some(v), Some(t)) => Some(format!("🎧 <#{v}> · {} · {} more", t.label(), p.queue.len())),
                        _ => None,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        self.players.with(&self.key(), |p| {
            let mut c = Card::new(Area::Music);
            match &p.now {
                Some(t) => {
                    let paused = p.paused_at.is_some();
                    let at = ((p.paused_at.unwrap_or(now_ms) - p.started_ms - p.paused_ms).max(0) / 1000).min(t.seconds.unwrap_or(i64::MAX));
                    // where and how: the small line on top
                    let state = if p.loading { "⏳ Getting it ready" } else if paused { "⏸️ Paused" } else { "🔊 Playing" };
                    let place = p.voice.as_ref().map(|v| format!(" in <#{v}>")).unwrap_or_default();
                    c = c.line(format!("-# {state}{place}")).line(format!("### {}", short(&t.title, 100)));
                    let mut who = Vec::new();
                    if let Some(a) = t.artist.as_ref().filter(|a| !a.is_empty()) { who.push(short(a, 50)); }
                    who.push(format!("added by <@{}>", t.by));
                    if let Some(site) = &t.site { who.push(site.clone()); }
                    c = c.line(who.join(" · "));
                    match t.seconds {
                        Some(total) if total > 0 => c = c.line(format!("`{}` {} `{}`", clock(at), crate::card::bar_text(at, total, 12), clock(total))),
                        _ => c = c.line("🔴 Live".to_string()),
                    }
                    // the album cover, small beside the song (a big one pushes the chat up)
                    c = c.picture(t.cover());
                }
                None => c = c.title("🎵 Music").line(if p.queue.is_empty() { "Nothing is playing yet. Join a voice channel, then press **Add a song** and type a song name or paste a link. `/music play` works too." } else { "Starting…" }),
            }
            let playing = p.now.is_some();
            // the five things people press most; the rest is in the menu under the queue
            c = c.button_with(self.mu("back"), "", ButtonStyle::Plain, Some("⏮️".into()))
                .button_with(self.mu("pause"), "", ButtonStyle::Primary, Some(if p.paused_at.is_some() || !playing { "▶️" } else { "⏸️" }.into()))
                .button_with(self.mu("skip"), "", ButtonStyle::Plain, Some("⏭️".into()))
                .button_with(self.mu("stop"), "", ButtonStyle::Danger, Some("⏹️".into()))
                .button_with(self.mu("add"), "Add a song", ButtonStyle::Good, Some("➕".into()));
            if !p.queue.is_empty() {
                let next: Vec<String> = p.queue.iter().take(3).enumerate().map(|(k, t)| {
                    let len = t.seconds.filter(|s| *s > 0).map(|s| format!(" · {}", clock(s))).unwrap_or_default();
                    format!("{}. {}{len}", k + 1, t.label())
                }).collect();
                let left: i64 = p.queue.iter().filter_map(|t| t.seconds).filter(|s| *s > 0).sum();
                let mut more = Vec::new();
                if p.queue.len() > 3 { more.push(format!("+{} more", p.queue.len() - 3)); }
                if left >= 60 { more.push(format!("{} min left in the queue", left / 60)); }
                let more = if more.is_empty() { String::new() } else { format!("\n-# {}", more.join(" · ")) };
                c = c.line("---").line(format!("**Up next**\n{}{more}", next.join("\n")));
            }
            if !others.is_empty() {
                let here = match (&p.voice, &p.now) { (Some(v), Some(_)) => format!("The song above is in <#{v}>. "), _ => String::new() };
                c = c.line("---").line(format!("**Also playing**\n{}\n-# {here}The buttons work on the music in your own voice channel. Press **Add a song** from another call and a free music bot comes to you.", others.join("\n")));
            }
            let repeat = match p.repeat { "one" => "🔂 Repeat this song", "all" => "🔁 Repeat the queue", _ => "Repeat off" };
            let shuffle = if p.shuffle { "🔀 Shuffle on" } else { "Shuffle off" };
            c = c.line(format!("-# 🔊 {vol}% · {repeat} · {shuffle}"));
            let mut more: Vec<(String, String, Option<String>)> = vec![
                ("Queue\nSee, reorder or remove songs".into(), "queue".into(), Some("📜".into())),
                ("Playlists\nPlay or save a playlist".into(), "lists".into(), Some("🎶".into())),
            ];
            if playing { more.push(("Lyrics\nThe words of this song".into(), "lyrics".into(), Some("🎤".into()))); }
            more.push(("Repeat\nOff, this song, or the whole queue".into(), "repeat".into(), Some("🔁".into())));
            more.push(("Shuffle\nMix up the queue".into(), "shuffle".into(), Some("🔀".into())));
            more.push(("Louder".into(), "up".into(), Some("🔊".into())));
            more.push(("Quieter".into(), "down".into(), Some("🔉".into())));
            if !media { more.push(("Media links\nLet YouTube and other sites play".into(), "media".into(), Some("🔗".into()))); }
            c.select(crate::Select { id: self.mu("more"), placeholder: "Queue, playlists, lyrics, repeat, shuffle, volume…".into(), min: 1, max: 1, options: more })
        })
    }
    /// This bot as another one of the server's music bots.
    fn as_slot(&self, slot: usize) -> Music<'_> {
        Music {
            db: self.db,
            settings: self.settings,
            dir: self.dir,
            players: self.players,
            guild: self.guild,
            slot,
            from: slot,
        }
    }
    /// The card of the player message that was pressed.
    fn shown_card(&self, now_ms: i64) -> Card {
        if self.from == self.slot {
            self.card(now_ms)
        } else {
            self.as_slot(self.from).card(now_ms)
        }
    }
    /// Where this bot's news goes (a song failed, it was disconnected): its own player, or else the main player.
    fn player_place(&self) -> Option<String> {
        self.data()
            .get(&self.dk("player"))
            .or_else(|| self.data().get("player"))
            .and_then(|s| s["channelId"].as_str().map(str::to_string))
    }
    /// The player messages, brought up to date: this bot's own (an older helper player) and the main one, which
    /// shows every music bot.
    fn refresh(&self, now_ms: i64) -> Vec<Action> {
        let edit = |m: &Music, key: &str| -> Option<Action> {
            let saved = m.data().get(key)?;
            Some(Action::Edit {
                channel: saved["channelId"].as_str()?.to_string(),
                message: saved["messageId"].as_str()?.to_string(),
                card: m.card(now_ms),
            })
        };
        let mut out: Vec<Action> = edit(self, &self.dk("player")).into_iter().collect();
        if self.slot != 0 {
            out.extend(edit(&self.as_slot(0), "player"));
        }
        out.extend(self.plan_next());
        out
    }

    /// Adds a song to the queue, keeping the limits. Gives its place (1 = next).
    fn enqueue(&self, p: &mut Player, mut t: Track) -> Result<usize, String> {
        let max = self.settings.int(self.guild, MODULE, "maxQueue") as usize;
        let per = self.settings.int(self.guild, MODULE, "maxPerMember") as usize;
        if p.queue.len() >= max {
            return Err(format!("The queue is full ({max} songs). Wait for some to play."));
        }
        if p.queue.iter().filter(|q| q.by == t.by).count() >= per {
            return Err(format!("You already have {per} songs waiting. Let others have a turn."));
        }
        if t.uid.is_empty() {
            t.uid = format!("{:x}", fastrand_u64());
        }
        if p.shuffle {
            let at = below(p.queue.len() + 1);
            p.queue.insert(at, t);
            return Ok(at + 1);
        }
        p.queue.push(t);
        Ok(p.queue.len())
    }
    /// If nothing is playing and something is queued, the next song starts.
    fn kick(&self, p: &mut Player, now_ms: i64) -> Option<Action> {
        if p.now.is_some() || p.queue.is_empty() {
            return None;
        }
        let voice = p.voice.clone()?;
        let t = p.queue.remove(0);
        p.now = Some(t.clone());
        p.started_ms = now_ms;
        p.paused_at = None;
        p.paused_ms = 0;
        p.idle_since = None;
        p.loading = true;
        // the voice layer forgets what it got ready when a song is played; it is asked again once this one starts
        p.preloaded = None;
        Some(self.music(MusicCmd::Play {
            voice,
            track: Box::new(t),
            volume: self.volume(),
            smooth: self.smooth(),
            filter: self.filter(),
            sound: self.sound(),
        }))
    }

    /// `/music play`, the Add form and the playlist picker all end up here: a query to look up.
    fn ask(&self, member: &Member, query: &str) -> Vec<Action> {
        let q = query.trim();
        if q.is_empty() {
            return private("Type a link, a radio station's name, or a song's name.");
        }
        let Some(voice) = self.dir.voice_of(self.guild, &member.id) else {
            return private("Join a voice channel first, then add a song.");
        };
        if let Some(no) = self.busy_elsewhere(member) {
            return no;
        }
        let lower = q.to_lowercase();
        let station = stations(&self.settings.list(self.guild, MODULE, "stations"))
            .into_iter()
            .find(|(n, _)| n.to_lowercase() == lower);
        if !audio_file_link(q) && station.is_none() && !self.media_on() {
            return private("Searching and links from YouTube, SoundCloud and similar sites are off in this server (those sites' terms forbid it). The bot's owner can turn them on with the 🔗 Media links button on the player. Links straight to an audio file, and the server's radio stations, always work.");
        }
        self.players.with(&self.key(), |p| {
            if p.voice.is_none() || p.now.is_none() {
                p.voice = Some(voice.clone());
            }
        });
        if let Some((name, url)) = station {
            return self.queue_found(
                &member.id,
                Ok(vec![Track { title: name, source: "radio".into(), url: Some(url), ..Default::default() }]),
                0,
            );
        }
        if audio_file_link(q) {
            let name = q.split(['?', '#']).next().unwrap_or(q).rsplit('/').next().unwrap_or("Song");
            let title = name.rsplit_once('.').map(|(a, _)| a).unwrap_or(name).replace("%20", " ");
            let site = q.split("//").nth(1).and_then(|r| r.split('/').next()).map(str::to_string);
            return self.queue_found(
                &member.id,
                Ok(vec![Track {
                    title: short(&title, 120),
                    source: "link".into(),
                    url: Some(q.to_string()),
                    site,
                    ..Default::default()
                }]),
                0,
            );
        }
        let mut out = private(format!("🔎 Looking up **{}**…", short(q, 100)));
        out.push(self.music(MusicCmd::Resolve { query: q.to_string(), by: member.id.clone(), voice }));
        out
    }

    pub fn uploads_on(&self) -> bool {
        self.settings.bool(self.guild, MODULE, "allowUploads")
    }
    /// A song file someone uploaded: queued like any song, or put in a playlist (`from` = the file's name and the
    /// playlist, when it came from a popup).
    fn ask_upload(&self, member: &Member, link: &str, from: Option<(&str, Option<&str>)>, now: i64) -> Vec<Action> {
        if !self.uploads_on() {
            return private("Uploading songs is turned off in this server. Staff can turn it on under Music.");
        }
        if !crate::forms::is_upload(link) {
            return private("Upload a song file to play it.");
        }
        let file = from.map(|f| f.0.to_string()).unwrap_or_else(|| {
            link.split(['?', '#']).next().unwrap_or(link).rsplit('/').next().unwrap_or("song").to_string()
        });
        let ext = file.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
        if !AUDIO_EXT.contains(&ext.as_str()) {
            return private("That file isn't a song. Upload an MP3, OGG, WAV, FLAC or M4A file.");
        }
        let title = file.rsplit_once('.').map(|(a, _)| a).unwrap_or(&file).replace(['_'], " ").replace("%20", " ");
        let track = Track {
            title: short(title.trim(), 120),
            source: "link".into(),
            url: Some(link.to_string()),
            credit: Some(format!("Uploaded by {}", short(&member.name, 40))),
            ..Default::default()
        };
        if let Some((_, Some(playlist))) = from {
            if let Err(no) = self.editable_playlist(member, playlist) {
                return no;
            }
            return self.put_in_playlist(&member.id, playlist, &[track], now);
        }
        let Some(voice) = self.dir.voice_of(self.guild, &member.id) else {
            return private("Join a voice channel first, then add a song.");
        };
        if let Some(no) = self.busy_elsewhere(member) {
            return no;
        }
        self.players.with(&self.key(), |p| {
            if p.voice.is_none() || p.now.is_none() {
                p.voice = Some(voice.clone());
            }
        });
        self.queue_found(&member.id, Ok(vec![track]), now)
    }
    /// When this bot is playing in another call than the member's (and so no bot is free for them), what to tell them.
    fn busy_elsewhere(&self, member: &Member) -> Option<Vec<Action>> {
        let voice = self.dir.voice_of(self.guild, &member.id)?;
        let busy = self.players.with(&self.key(), |p| {
            p.voice.clone().filter(|v| *v != voice && (p.now.is_some() || !p.queue.is_empty()))
        })?;
        Some(private(if self.dir.slots(self.guild).len() > 1 {
            format!("Every music bot is busy in another call right now (this one is in <#{busy}>). Join that channel to add songs, or try again when one finishes.")
        } else {
            format!("I'm already playing in <#{busy}>. Join that channel to add songs. For music in two calls at once, the bot's owner can add another music bot under **Music bots** in the Good Boy app.")
        }))
    }
    /// What a lookup found (or why it found nothing). The first action is for the person who asked. A lookup asked
    /// for a playlist (Add a song) goes into that playlist instead of the queue.
    pub fn found(&self, by: &str, result: Result<Vec<Track>, String>, now_ms: i64) -> Vec<Action> {
        let wait = self.dk(&format!("topl:{by}"));
        if let Some(w) = self.data().get(&wait) {
            self.data().delete(&wait);
            if now_ms - w["at"].as_i64().unwrap_or(0) < 5 * 60_000 {
                return match result {
                    Ok(t) if !t.is_empty() => self.put_in_playlist(by, w["id"].as_str().unwrap_or(""), &t[..1], now_ms),
                    Ok(_) => private("Nothing was found for that, so nothing was added to the playlist."),
                    Err(why) => private(why),
                };
            }
        }
        self.queue_found(by, result, now_ms)
    }
    fn queue_found(&self, by: &str, result: Result<Vec<Track>, String>, now_ms: i64) -> Vec<Action> {
        let tracks = match result {
            Ok(t) if !t.is_empty() => t,
            Ok(_) => return private("Nothing was found for that."),
            Err(why) => return private(why),
        };
        let front = self.data().get(&self.dk("playnext")).is_some_and(|v| v.as_str() == Some(by));
        if front {
            self.data().delete(&self.dk("playnext"));
        }
        let (said, start) = self.players.with(&self.key(), |p| {
            let (mut added, mut full, mut first) = (0, None, None);
            for mut t in tracks.into_iter() {
                t.by = by.to_string();
                match self.enqueue(p, t.clone()) {
                    Ok(place) => {
                        added += 1;
                        first.get_or_insert((t, place));
                    }
                    Err(why) => {
                        full = Some(why);
                        break;
                    }
                }
            }
            if front && added > 0 && p.queue.len() >= added {
                // "play next": the new songs go to the front, in the order they were asked for
                let at = p.queue.len() - added;
                let moved: Vec<Track> = p.queue.drain(at..).collect();
                for (k, t) in moved.into_iter().enumerate() {
                    p.queue.insert(k, t);
                }
            }
            let start = self.kick(p, now_ms);
            let said = match (added, first) {
                (0, _) => full.unwrap_or_else(|| "Nothing was added.".into()),
                (1, Some((t, place))) => {
                    if start.is_some() {
                        format!("▶️ Playing {}", t.label())
                    } else {
                        format!("➕ Added {} · #{place} in the queue", t.label())
                    }
                }
                (n, _) => format!("➕ Added **{n}** songs{}", full.map(|f| format!(". {f}")).unwrap_or_default()),
            };
            (said, start)
        });
        let mut out = private(said);
        out.extend(start);
        out.extend(self.refresh(now_ms));
        out
    }

    pub fn command(&self, ev: &CommandEvent) -> Vec<Action> {
        let arg = |k: &str| ev.args.get(k).map(String::as_str).unwrap_or("");
        match ev.sub.as_deref().unwrap_or("player") {
            "player" => {
                if !crate::perms::allowed(
                    self.db,
                    self.guild,
                    &ev.member,
                    crate::perms::Perm { key: "music.player", level: crate::perms::Level::Moderator(None) },
                ) {
                    return private("You don't have permission for that (`music.player`).");
                }
                let mut out = private(format!("The music player is posted in <#{}>.", ev.place.channel));
                if let Some(old) = self.data().get(&self.dk("player")) {
                    if let (Some(c), Some(m)) = (old["channelId"].as_str(), old["messageId"].as_str()) {
                        out.push(Action::Delete { channel: c.into(), message: m.into() });
                    }
                }
                out.push(Action::Post {
                    channel: ev.place.channel.clone(),
                    card: self.card(ev.at_ms),
                    note: "music-player".into(),
                    ping: Vec::new(),
                    roles: Vec::new(),
                });
                self.data().set(&self.dk("player-pending"), &json!(ev.place.channel));
                out
            }
            "play" if !arg("file").is_empty() => self.ask_upload(&ev.member, arg("file"), None, ev.at_ms),
            "play" => self.ask(&ev.member, arg("song")),
            "playnext" => {
                self.data().set(&self.dk("playnext"), &json!(ev.member.id));
                self.ask(&ev.member, arg("song"))
            }
            // /music pause pauses or carries on; /music resume (now hidden) still carries on
            "pause" => {
                let paused = self.players.with(&self.key(), |p| p.paused_at.is_some());
                self.pause_set(&ev.member, !paused, ev.at_ms)
            }
            "resume" => self.pause_set(&ev.member, false, ev.at_ms),
            "now" => vec![Action::Reply {
                card: {
                    let mut c = self.card(ev.at_ms);
                    c.private = true;
                    c
                },
            }],
            "remove" => self.remove(&ev.member, arg("position").parse().unwrap_or(0), ev.at_ms),
            "clear" => self.clear(&ev.member, ev.at_ms),
            "repeat" if !arg("mode").is_empty() => self.set_repeat(arg("mode"), ev.at_ms),
            "skipto" => self.skip_to(&ev.member, arg("position").parse().unwrap_or(0), ev.at_ms),
            "seek" | "forward" | "rewind" => {
                self.seek(&ev.member, ev.sub.as_deref().unwrap_or("seek"), arg("time"), arg("seconds"), ev.at_ms)
            }
            "voice join" => self.move_to(&ev.member, None, ev.at_ms, true),
            "voice move" => self.move_to(&ev.member, Some(arg("channel")).filter(|c| !c.is_empty()), ev.at_ms, false),
            "voice stay" => self.stay(
                &ev.member,
                matches!(arg("on").to_lowercase().as_str(), "yes" | "y" | "true" | "on" | "1"),
                ev.at_ms,
            ),
            "grab" => self.grab(&ev.member),
            "voteskip" => self.press(&ev.member, "skip", ev.at_ms, false),
            "favorite add" => self.favorite_add(&ev.member),
            "favorite list" => self.favorite_list(&ev.member),
            "favorite play" => self.favorite_play(&ev.member, arg("number").parse().unwrap_or(0)),
            "favorite remove" => self.favorite_remove(&ev.member, arg("number").parse().unwrap_or(0)),
            "voice bots" => self.bots(),
            "sound volume" => self.set_volume(&ev.member, arg("percent").parse().unwrap_or(70), ev.at_ms),
            "sound filter" => self.set_filter(&ev.member, arg("filter"), ev.at_ms),
            "save" | "playlist save" => self.save(&ev.member, arg("name"), ev.at_ms),
            "playlists" | "playlist list" => self.pick_playlist(&ev.member),
            "playlist new" => self.new_playlist(&ev.member, arg("name"), ev.at_ms),
            "playlist add" => self.playlist_add_start(&ev.member, arg("song"), ev.at_ms),
            other => self.press(&ev.member, other, ev.at_ms, false),
        }
    }
    pub fn button(&self, ev: &ButtonEvent, rest: &str) -> Vec<Action> {
        // the player's menu: each choice does what its old button did
        if rest == "more" {
            let Some(what) = ev.values.first() else { return Vec::new() };
            return self.press(&ev.member, what, ev.at_ms, true);
        }
        if rest == "pl" {
            let Some(id) = ev.values.first() else { return private("Pick a playlist.") };
            return self.song_picker(&ev.member, id, 0);
        }
        if let Some(r) = rest.strip_prefix("plpg:") {
            let (id, page) = r.rsplit_once(':').unwrap_or((r, "0"));
            return self.song_picker(&ev.member, id, page.parse().unwrap_or(0));
        }
        if let Some(out) = self.playlist_press(ev, rest) {
            return out;
        }
        if let Some(id) = rest.strip_prefix("plall:") {
            return self.play_playlist(&ev.member, id, None, false, ev.at_ms);
        }
        if let Some(id) = rest.strip_prefix("plshuf:") {
            return self.play_playlist(&ev.member, id, None, true, ev.at_ms);
        }
        if let Some(r) = rest.strip_prefix("pls:") {
            let picked: Vec<usize> = ev.values.iter().filter_map(|v| v.parse().ok()).collect();
            if picked.is_empty() {
                return private("Pick at least one song.");
            }
            return self.play_playlist(&ev.member, r, Some(picked), false, ev.at_ms);
        }
        if let Some(page) = rest.strip_prefix("qpg:") {
            return vec![Action::Update { card: self.queue_card(&ev.member, page.parse().unwrap_or(0), None) }];
        }
        if let Some(page) = rest.strip_prefix("qrm:") {
            let page = page.parse().unwrap_or(0);
            // who may take out which song is worked out first (it looks at the player too)
            let picked: Vec<Track> = self
                .players
                .with(&self.key(), |p| p.queue.iter().filter(|t| ev.values.contains(&t.uid)).cloned().collect());
            let allowed: Vec<String> =
                picked.iter().filter(|t| self.can_control(&ev.member, Some(t))).map(|t| t.uid.clone()).collect();
            let kept = picked.len() - allowed.len();
            let gone = self.players.with(&self.key(), |p| {
                let before = p.queue.len();
                p.queue.retain(|t| !allowed.contains(&t.uid));
                before - p.queue.len()
            });
            let note = match (gone, kept) {
                (0, 0) => "Those songs had already left the queue.".to_string(),
                (0, _) => {
                    "You can only take out songs you added. Someone with the DJ role can take out any song.".to_string()
                }
                (n, 0) => format!("🗑️ Took {} out of the queue.", plural(n, "song")),
                (n, k) => format!("🗑️ Took {} out. {} were added by someone else, so they stay.", plural(n, "song"), k),
            };
            let mut out = vec![Action::Update { card: self.queue_card(&ev.member, page, Some(note)) }];
            out.extend(self.refresh(ev.at_ms));
            return out;
        }
        if rest == "qclear" {
            let mine_only = !self.can_control(&ev.member, None);
            let n = self.players.with(&self.key(), |p| {
                let before = p.queue.len();
                p.queue.retain(|t| mine_only && t.by != ev.member.id);
                before - p.queue.len()
            });
            let note = match (n, mine_only) {
                (0, _) => "There was nothing to take out.".to_string(),
                (n, true) => format!("🗑️ Took out your {}.", plural(n, "song")),
                (n, false) => format!("🗑️ Cleared the queue ({}).", plural(n, "song")),
            };
            let mut out = vec![Action::Update { card: self.queue_card(&ev.member, 0, Some(note)) }];
            out.extend(self.refresh(ev.at_ms));
            return out;
        }
        if rest == "qmix" {
            let n = self.players.with(&self.key(), |p| {
                spread_shuffle(&mut p.queue);
                p.queue.len()
            });
            let note =
                if n < 2 { "There's nothing to mix up yet.".to_string() } else { format!("🔀 Mixed up {n} songs.") };
            let mut out = vec![Action::Update { card: self.queue_card(&ev.member, 0, Some(note)) }];
            out.extend(self.refresh(ev.at_ms));
            return out;
        }
        self.press(&ev.member, rest, ev.at_ms, true)
    }

    /// The queue, a page at a time, for one member: what's playing, what's next, and a list to pick songs to take
    /// out (their own, or any with the DJ role).
    fn queue_card(&self, m: &Member, page: usize, note: Option<String>) -> Card {
        const PER: usize = 10;
        let (now, queue, shuffle) = self.players.with(&self.key(), |p| (p.now.clone(), p.queue.clone(), p.shuffle));
        let pages = queue.len().div_ceil(PER).max(1);
        let page = page.min(pages - 1);
        let mut c = Card::new(Area::Music).title("📜 Queue").private();
        if let Some(n) = note {
            c = c.line(n);
        }
        match &now {
            Some(t) => c = c.line(format!("**Now playing:** {}", t.label())),
            None => c = c.line("Nothing is playing right now."),
        }
        let shown: Vec<(usize, &Track)> = queue.iter().enumerate().skip(page * PER).take(PER).collect();
        if shown.is_empty() {
            c = c.line("The queue is empty. Press **Add** on the player to add songs.");
        } else {
            let lines: Vec<String> = shown
                .iter()
                .map(|(k, t)| {
                    let time = t.seconds.filter(|s| *s > 0).map(|s| format!(" · {}", clock(s))).unwrap_or_default();
                    format!("{}. {} · <@{}>{time}", k + 1, t.label(), t.by)
                })
                .collect();
            c = c.line("---").line(short(&lines.join("\n"), 3500));
        }
        let total: i64 = queue.iter().filter_map(|t| t.seconds).filter(|s| *s > 0).sum();
        let mut foot = vec![plural(queue.len(), "song")];
        if total > 0 {
            foot.push(format!("{} in all", clock(total)));
        }
        if shuffle {
            foot.push("🔀 Shuffle on".into());
        }
        if pages > 1 {
            foot.push(format!("Page {} of {pages}", page + 1));
        }
        c = c.line(format!("-# {}", foot.join(" · ")));
        // the songs on this page this member may take out
        let options: Vec<(String, String, Option<String>)> = shown
            .iter()
            .filter(|(_, t)| self.can_control(m, Some(t)))
            .map(|(k, t)| {
                let name = match &t.artist {
                    Some(a) if !a.is_empty() => format!("{}. {} · {}", k + 1, t.title, a),
                    _ => format!("{}. {}", k + 1, t.title),
                };
                (short(&name, 100), t.uid.clone(), Some("🗑️".to_string()))
            })
            .collect();
        if !options.is_empty() {
            c = c.select(crate::card::Select {
                id: self.mu(&format!("qrm:{page}")),
                placeholder: "Pick songs to take out of the queue".into(),
                min: 1,
                max: options.len() as u8,
                options,
            });
        }
        if page > 0 {
            c = c.button_with(self.mu(&format!("qpg:{}", page - 1)), "Back", ButtonStyle::Plain, Some("◀️".into()));
        }
        if page + 1 < pages {
            c = c.button_with(
                self.mu(&format!("qpg:{}", page + 1)),
                "Next page",
                ButtonStyle::Plain,
                Some("▶️".into()),
            );
        }
        if queue.len() > 1 {
            c = c.button_with(self.mu("qmix"), "Mix up", ButtonStyle::Plain, Some("🔀".into()));
        }
        if !queue.is_empty() {
            let all = self.can_control(m, None);
            if all || queue.iter().any(|t| t.by == m.id) {
                c = c.button_with(
                    self.mu("qclear"),
                    if all { "Clear the queue" } else { "Take out my songs" },
                    ButtonStyle::Danger,
                    Some("🗑️".into()),
                );
            }
        }
        c
    }

    /// The player's buttons (and the commands that do the same).
    /// Is this member in a different voice channel from the one this player is in?
    fn elsewhere(&self, m: &Member) -> bool {
        let theirs = self.dir.voice_of(self.guild, &m.id);
        self.players.with(&self.key(), |p| p.voice.clone()).is_some_and(|v| theirs.as_ref() != Some(&v))
    }
    /// Is this member in a voice channel, but not the one this player is in?
    fn in_other_call(&self, m: &Member) -> bool {
        self.dir.voice_of(self.guild, &m.id).is_some() && self.elsewhere(m)
    }
    /// Says no to a control, and when the reason is that they are in another call, says what to do instead.
    fn nope(&self, m: &Member, normal: &str) -> Vec<Action> {
        if self.in_other_call(m) {
            private("No music is playing in your voice channel, so there is nothing here for that button to change. Press **Add** and a free music bot will come to your call.")
        } else {
            private(normal)
        }
    }
    fn press(&self, m: &Member, what: &str, now: i64, from_card: bool) -> Vec<Action> {
        let now_track = self.players.with(&self.key(), |p| p.now.clone());
        let update = |out: &mut Vec<Action>| {
            if !from_card || self.from != self.slot {
                out.extend(self.refresh(now));
            }
        };
        let answer = |text: String| -> Vec<Action> {
            if from_card {
                vec![
                    Action::Update { card: self.shown_card(now) },
                    Action::FollowUp { card: Card::new(Area::Music).line(text).private() },
                ]
            } else {
                private(text)
            }
        };
        match what {
            // "Start mine" on older player messages: the press was already sent to a free bot, so it is the same as Add
            "add" | "start" => {
                if let Some(no) = self.busy_elsewhere(m) {
                    return no;
                }
                vec![add_form(self.mu("add"), "Add music", self.uploads_on())]
            }
            "queue" => vec![Action::Reply { card: self.queue_card(m, 0, None) }],
            "lyrics" => match now_track {
                Some(t) => {
                    let mut out = private(format!("🎤 Finding the words to {}…", t.label()));
                    out.push(self.music(MusicCmd::Lyrics { title: t.title.clone(), artist: t.artist.clone() }));
                    out
                }
                None => private("Nothing is playing."),
            },
            "lists" => self.pick_playlist(m),
            "media" => self.media_prompt(m),
            "mediaon" | "mediaoff" => self.media_set(m, what == "mediaon", now),
            "pause" => {
                let Some(t) = now_track else { return private("Nothing is playing.") };
                if !self.can_control(m, Some(&t)) {
                    return self.nope(
                        m,
                        "Only the person who added this song, a DJ, or someone with Manage Channels can do that.",
                    );
                }
                let paused = self.players.with(&self.key(), |p| match p.paused_at.take() {
                    Some(at) => {
                        p.paused_ms += now - at;
                        false
                    }
                    None => {
                        p.paused_at = Some(now);
                        true
                    }
                });
                let mut out = answer(if paused { "⏸️ Paused.".into() } else { "▶️ Playing again.".into() });
                out.push(self.music(if paused { MusicCmd::Pause } else { MusicCmd::Resume }));
                update(&mut out);
                out
            }
            "skip" => {
                let Some(t) = now_track else { return private("Nothing is playing.") };
                if !self.can_control(m, Some(&t)) {
                    if !self.settings.bool(self.guild, MODULE, "voteSkip") || self.in_other_call(m) {
                        return self.nope(
                            m,
                            "Only the person who added this song, a DJ, or someone with Manage Channels can skip it.",
                        );
                    }
                    if let Some(said) = self.vote(m) {
                        return said;
                    }
                }
                // a skipped song is done with, even when repeating one: it is not played again
                self.players.with(&self.key(), |p| {
                    p.history.push(t.clone());
                    p.now = None;
                });
                let mut out = answer(format!("⏭️ Skipped {}.", t.label()));
                out.push(self.music(MusicCmd::Stop));
                out.extend(self.players.with(&self.key(), |p| {
                    p.history.truncate(20);
                    self.kick(p, now)
                }));
                update(&mut out);
                out
            }
            "back" => {
                let Some(prev) = self.players.with(&self.key(), |p| p.history.pop()) else {
                    return private("There's no song before this one.");
                };
                if !self.can_control(m, now_track.as_ref()) {
                    return self.nope(m, "Only a DJ, or someone with Manage Channels, can go back.");
                }
                self.players.with(&self.key(), |p| {
                    if let Some(cur) = p.now.take() {
                        p.queue.insert(0, cur);
                    }
                    p.queue.insert(0, prev.clone());
                });
                let mut out = answer(format!("⏮️ Back to {}.", prev.label()));
                if now_track.is_some() {
                    out.push(self.music(MusicCmd::Stop));
                }
                out.extend(self.players.with(&self.key(), |p| self.kick(p, now)));
                update(&mut out);
                out
            }
            "stop" => {
                if !self.can_control(m, now_track.as_ref()) {
                    return self
                        .nope(m, "Only a DJ, or someone with Manage Channels, can stop the music for everyone.");
                }
                self.players.with(&self.key(), |p| {
                    p.queue.clear();
                    p.now = None;
                    p.paused_at = None;
                    p.idle_since = Some(now);
                    p.loading = false;
                });
                let mut out = answer("⏹️ Stopped, and the queue is cleared.".into());
                out.push(self.music(MusicCmd::Leave));
                self.players.with(&self.key(), |p| p.voice = None);
                update(&mut out);
                out
            }
            "down" | "up" => {
                let v = self.volume() as i64 + if what == "up" { 10 } else { -10 };
                self.set_volume(m, v, now)
            }
            "repeat" => {
                let r = self.players.with(&self.key(), |p| {
                    p.repeat = next_repeat(p.repeat);
                    p.repeat
                });
                let mut out = answer(match r {
                    "one" => "🔂 Repeating this song.".into(),
                    "all" => "🔁 Repeating the whole queue.".into(),
                    _ => "Repeat is off.".into(),
                });
                update(&mut out);
                out
            }
            "shuffle" => {
                let (on, n) = self.players.with(&self.key(), |p| {
                    p.shuffle = !p.shuffle;
                    if p.shuffle {
                        spread_shuffle(&mut p.queue);
                    }
                    (p.shuffle, p.queue.len())
                });
                let mut out = answer(match (on, n) {
                    (true, 0 | 1) => "🔀 Shuffle is on. Songs added from now on go in at random places.".into(),
                    (true, n) => format!("🔀 Shuffle is on. The {n} songs in the queue are mixed up, and songs added from now on go in at random places."),
                    (false, _) => "Shuffle is off. New songs go at the end of the queue again.".into(),
                });
                update(&mut out);
                out
            }
            "mix" => {
                let n = self.players.with(&self.key(), |p| {
                    spread_shuffle(&mut p.queue);
                    p.queue.len()
                });
                let mut out = answer(if n < 2 {
                    "There's nothing to mix up yet.".into()
                } else {
                    format!("🔀 Mixed up {n} songs.")
                });
                update(&mut out);
                out
            }
            _ => private("That button is from an older message. Use `/music player` again."),
        }
    }

    /// Whether this member may steer the music (skip, move the bot, seek...).
    fn steer(&self, m: &Member, why: &str) -> Option<Vec<Action>> {
        let now = self.players.with(&self.key(), |p| p.now.clone());
        if self.can_control(m, now.as_ref()) {
            None
        } else {
            Some(private(why))
        }
    }
    fn pause_set(&self, m: &Member, pause: bool, now: i64) -> Vec<Action> {
        let Some(t) = self.players.with(&self.key(), |p| p.now.clone()) else { return private("Nothing is playing.") };
        if !self.can_control(m, Some(&t)) {
            return private("Only the person who added this song, a DJ, or someone with Manage Channels can do that.");
        }
        let changed = self.players.with(&self.key(), |p| match (p.paused_at, pause) {
            (None, true) => {
                p.paused_at = Some(now);
                true
            }
            (Some(at), false) => {
                p.paused_ms += now - at;
                p.paused_at = None;
                true
            }
            _ => false,
        });
        if !changed {
            return private(if pause { "It's already paused." } else { "It's already playing." });
        }
        let mut out = private(if pause { "⏸️ Paused." } else { "▶️ Playing again." });
        out.push(self.music(if pause { MusicCmd::Pause } else { MusicCmd::Resume }));
        out.extend(self.refresh(now));
        out
    }
    fn remove(&self, m: &Member, n: usize, now: i64) -> Vec<Action> {
        let gone = self.players.with(&self.key(), |p| {
            if n >= 1 && n <= p.queue.len() {
                Some(p.queue[n - 1].clone())
            } else {
                None
            }
        });
        let Some(t) = gone else { return private("There's no song at that place in the queue.") };
        if t.by != m.id && !self.can_control(m, None) {
            return private("Only the person who added it, a DJ, or someone with Manage Channels can take it out.");
        }
        self.players.with(&self.key(), |p| {
            if n >= 1 && n <= p.queue.len() {
                p.queue.remove(n - 1);
            }
        });
        let mut out = private(format!("🗑️ Removed {}.", t.label()));
        out.extend(self.refresh(now));
        out
    }
    fn clear(&self, m: &Member, now: i64) -> Vec<Action> {
        if let Some(no) = self.steer(m, "Only a DJ, or someone with Manage Channels, can clear the queue.") {
            return no;
        }
        let n = self.players.with(&self.key(), |p| {
            let n = p.queue.len();
            p.queue.clear();
            n
        });
        let mut out = private(if n == 0 {
            "The queue is already empty.".to_string()
        } else {
            format!("🧹 Cleared {n} song{}.", if n == 1 { "" } else { "s" })
        });
        out.extend(self.refresh(now));
        out
    }
    fn set_repeat(&self, mode: &str, now: i64) -> Vec<Action> {
        let r: &'static str = match mode {
            "one" => "one",
            "all" => "all",
            _ => "off",
        };
        self.players.with(&self.key(), |p| p.repeat = r);
        let mut out = private(match r {
            "one" => "🔂 Repeating this song.",
            "all" => "🔁 Repeating the whole queue.",
            _ => "Repeat is off.",
        });
        out.extend(self.refresh(now));
        out
    }
    fn skip_to(&self, m: &Member, n: usize, now: i64) -> Vec<Action> {
        let len = self.players.with(&self.key(), |p| p.queue.len());
        if n < 1 || n > len {
            return private("There's no song at that place in the queue.");
        }
        if let Some(no) = self.steer(m, "Only a DJ, or someone with Manage Channels, can jump around the queue.") {
            return no;
        }
        let mut out = Vec::new();
        let cur = self.players.with(&self.key(), |p| {
            for _ in 1..n {
                let t = p.queue.remove(0);
                p.history.push(t);
            }
            p.history.truncate(20);
            let c = p.now.take();
            if let Some(c) = &c {
                p.history.push(c.clone());
            }
            c
        });
        out.extend(private(format!("⏭️ Jumped to #{n}.")));
        if cur.is_some() {
            out.push(self.music(MusicCmd::Stop));
        }
        out.extend(self.players.with(&self.key(), |p| self.kick(p, now)));
        out.extend(self.refresh(now));
        out
    }
    /// "90", "1:30" or "1:02:03" as seconds.
    pub fn parse_time(t: &str) -> Option<u64> {
        let parts: Vec<&str> = t.trim().split(':').collect();
        if parts.is_empty() || parts.len() > 3 {
            return None;
        }
        let mut total = 0u64;
        for p in &parts {
            total = total.checked_mul(60)?.checked_add(p.trim().parse::<u64>().ok()?)?;
        }
        Some(total)
    }
    fn seek(&self, m: &Member, how: &str, time: &str, secs: &str, now: i64) -> Vec<Action> {
        let Some(t) = self.players.with(&self.key(), |p| p.now.clone()) else { return private("Nothing is playing.") };
        if !self.can_control(m, Some(&t)) {
            return private("Only the person who added this song, a DJ, or someone with Manage Channels can do that.");
        }
        if t.source == "radio" || t.seconds.unwrap_or(0) <= 0 {
            return private("A live stream can't be skipped through.");
        }
        let at = self
            .players
            .with(&self.key(), |p| ((p.paused_at.unwrap_or(now) - p.started_ms - p.paused_ms).max(0) / 1000) as u64);
        let step = secs.trim().parse::<u64>().unwrap_or(10);
        let to = match how {
            "forward" => at + step,
            "rewind" => at.saturating_sub(step),
            _ => match time.trim() {
                t if t.starts_with('+') => at + Self::parse_time(&t[1..]).unwrap_or(10),
                t if t.starts_with('-') => at.saturating_sub(Self::parse_time(&t[1..]).unwrap_or(10)),
                t => match Self::parse_time(t) {
                    Some(s) => s,
                    None => {
                        return private("Say a time like `90` or `1:30`, or `+10` and `-10` to skip ahead or back.")
                    }
                },
            },
        };
        let total = t.seconds.unwrap_or(0) as u64;
        if to >= total {
            return private(format!("That's past the end of the song ({}).", clock(total as i64)));
        }
        self.players.with(&self.key(), |p| {
            p.started_ms = now - (to as i64) * 1000;
            p.paused_ms = 0;
            if p.paused_at.is_some() {
                p.paused_at = Some(now);
            }
        });
        let mut out = private(format!("⏩ {}", clock(to as i64)));
        out.push(self.music(MusicCmd::Seek(to)));
        out.extend(self.refresh(now));
        out
    }
    /// `/music join` and `/music move`: bring the bot to a voice channel, keeping whatever plays.
    fn move_to(&self, m: &Member, channel: Option<&str>, now: i64, join: bool) -> Vec<Action> {
        let dest = match channel.map(str::to_string).or_else(|| self.dir.voice_of(self.guild, &m.id)) {
            Some(d) => d,
            None => return private("Join a voice channel first, or pick one."),
        };
        if !self.dir.channels(self.guild).iter().any(|c| c.id == dest && c.kind == "voice")
            && !self.dir.channels(self.guild).is_empty()
        {
            return private("That is not a voice channel.");
        }
        let (here, busy) =
            self.players.with(&self.key(), |p| (p.voice.clone(), p.now.is_some() || !p.queue.is_empty()));
        if here.as_deref() == Some(dest.as_str()) {
            return private(format!("I'm already in <#{dest}>."));
        }
        if busy && !self.can_control(m, None) {
            return private("Only a DJ, someone with Manage Channels, or the person who started it can move the bot while music is playing.");
        }
        self.players.with(&self.key(), |p| {
            p.voice = Some(dest.clone());
            p.idle_since = Some(now);
        });
        let mut out =
            private(if join { format!("👋 Joining <#{dest}>.") } else { format!("➡️ Moving to <#{dest}>.") });
        out.push(self.music(if busy || here.is_some() {
            MusicCmd::Move { voice: dest }
        } else {
            MusicCmd::Join { voice: dest }
        }));
        out.extend(self.refresh(now));
        out
    }
    fn stay(&self, m: &Member, on: bool, now: i64) -> Vec<Action> {
        if !(m.perms & (MANAGE_CHANNELS | crate::perms::ADMINISTRATOR) != 0
            || self.settings.text(self.guild, MODULE, "djRole").is_some_and(|r| m.roles.contains(&r)))
        {
            return private("Only a DJ, or someone with Manage Channels, can change that.");
        }
        let _ = self.settings.set(self.guild, MODULE, "stay", &json!(on));
        if on {
            self.players.with(&self.key(), |p| p.idle_since = None);
        } else {
            self.players.with(&self.key(), |p| p.idle_since = Some(now));
        }
        private(if on {
            "📌 I'll stay in voice, even when nothing is playing."
        } else {
            "I'll leave voice after a while with nothing playing."
        })
    }
    /// A vote to skip. None when the vote carried (the song is skipped); otherwise what to tell the voter.
    fn vote(&self, m: &Member) -> Option<Vec<Action>> {
        let (voice, started) = self.players.with(&self.key(), |p| (p.voice.clone(), p.started_ms));
        let here = voice.map(|v| self.dir.in_voice(self.guild, &v)).unwrap_or_default();
        if !here.contains(&m.id) {
            return Some(private("Join the voice channel the music is playing in to vote."));
        }
        let percent = self.settings.int(self.guild, MODULE, "voteSkipPercent").clamp(10, 100) as usize;
        let needed = (here.len() * percent).div_ceil(100).max(1);
        let votes = self.players.with(&self.key(), |p| {
            if p.votes.0 != started {
                p.votes = (started, Vec::new());
            }
            if !p.votes.1.contains(&m.id) {
                p.votes.1.push(m.id.clone());
            }
            p.votes.1.iter().filter(|v| here.contains(v)).count()
        });
        if votes >= needed {
            return None;
        }
        Some(vec![Action::Reply {
            card: Card::new(Area::Music)
                .line(format!("🗳️ Vote counted: **{votes}** of **{needed}** needed to skip."))
                .private(),
        }])
    }
    fn favorites(&self, m: &Member) -> Vec<Track> {
        self.data().get(&format!("fav:{}", m.id)).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }
    fn favorite_add(&self, m: &Member) -> Vec<Action> {
        let Some(t) = self.players.with(&self.key(), |p| p.now.clone()) else { return private("Nothing is playing.") };
        let mut list = self.favorites(m);
        let same = |a: &Track| a.title == t.title && a.artist == t.artist;
        if list.iter().any(same) {
            return private("That song is already in your favorites.");
        }
        if list.len() >= 50 {
            return private("You can keep up to 50 favorites. Take one off first with `/music favorite remove`.");
        }
        list.push(Track { by: m.id.clone(), ..t.clone() });
        self.data().set(&format!("fav:{}", m.id), &serde_json::to_value(&list).unwrap_or_default());
        private(format!("⭐ Saved {} to your favorites ({} saved).", t.label(), list.len()))
    }
    fn favorite_list(&self, m: &Member) -> Vec<Action> {
        let list = self.favorites(m);
        if list.is_empty() {
            return private("You have no favorites yet. Use `/music favorite add` while a song plays.");
        }
        let lines: Vec<String> = list.iter().enumerate().map(|(k, t)| format!("{}. {}", k + 1, t.label())).collect();
        vec![Action::Reply {
            card: Card::new(Area::Music)
                .title("⭐ Your favorites")
                .line(short(&lines.join("\n"), 3800))
                .line("-# Queue one with `/music favorite play`, remove one with `/music favorite remove`.")
                .private(),
        }]
    }
    fn favorite_play(&self, m: &Member, n: usize) -> Vec<Action> {
        let list = self.favorites(m);
        let Some(t) = n.checked_sub(1).and_then(|k| list.get(k)) else {
            return private("You don't have a favorite with that number. See `/music favorite list`.");
        };
        let query = t.page.clone().or(t.url.clone()).filter(|u| u.starts_with("http")).unwrap_or_else(|| t.label());
        self.ask(m, &query)
    }
    fn favorite_remove(&self, m: &Member, n: usize) -> Vec<Action> {
        let mut list = self.favorites(m);
        let Some(k) = n.checked_sub(1).filter(|k| *k < list.len()) else {
            return private("You don't have a favorite with that number. See `/music favorite list`.");
        };
        let gone = list.remove(k);
        self.data().set(&format!("fav:{}", m.id), &serde_json::to_value(&list).unwrap_or_default());
        private(format!("Removed {} from your favorites.", gone.label()))
    }
    fn grab(&self, m: &Member) -> Vec<Action> {
        let Some(t) = self.players.with(&self.key(), |p| p.now.clone()) else { return private("Nothing is playing.") };
        let mut lines = vec![format!("🎵 {}", t.label())];
        if let Some(u) = t.page.clone().or(t.url.clone()).filter(|u| u.starts_with("http")) {
            lines.push(u);
        }
        vec![
            Action::Dm {
                user: m.id.clone(),
                card: Card::new(Area::Music).title("Saved for you").line(lines.join("\n")),
                or_in: None,
            },
            private("📨 Sent you the song.").remove(0),
        ]
    }
    /// The music bots this server can use: the main bot and any helper bots that are in the server.
    fn bots(&self) -> Vec<Action> {
        let present = self.dir.slots(self.guild);
        let mut lines = Vec::new();
        for h in self.dir.helpers() {
            let here = present.contains(&h.slot);
            let busy = self.players.with(&slot_key(self.guild, h.slot), |p| p.voice.clone());
            let state = match (here, busy) { (true, Some(v)) => format!("playing in <#{v}>"), (true, None) => "free".into(), (false, _) => format!("not in this server yet · [add it](https://discord.com/oauth2/authorize?client_id={}&scope=bot&permissions=3146752)", h.id) };
            lines.push(format!("**{}** · {state}", h.name));
        }
        let main = self.players.with(&slot_key(self.guild, 0), |p| p.voice.clone());
        let mut all =
            vec![format!("**The main bot** · {}", main.map(|v| format!("in <#{v}>")).unwrap_or_else(|| "free".into()))];
        all.extend(lines);
        let extra = if self.dir.helpers().is_empty() {
            "\n\nWant more music bots playing at the same time in different channels? The bot's owner can add more under **Music bots** in the Good Boy app."
        } else {
            "\n\nEach bot plays in its own voice channel. Use `/music play` in the channel you want."
        };
        vec![Action::Reply {
            card: Card::new(Area::Music).title("🎶 Music bots").line(format!("{}{extra}", all.join("\n"))).private(),
        }]
    }

    fn set_filter(&self, m: &Member, name: &str, now: i64) -> Vec<Action> {
        if !self.can_control(m, self.players.with(&self.key(), |p| p.now.clone()).as_ref()) {
            return private(
                "Only a DJ, or someone with Manage Channels, can change the sound while others are listening.",
            );
        }
        let name = if matches!(name, "bassboost" | "nightcore" | "slowed") { name } else { "off" };
        let _ = self.settings.set(self.guild, MODULE, "filter", &json!(name));
        let label = match name {
            "bassboost" => "Bass boost",
            "nightcore" => "Nightcore",
            "slowed" => "Slowed",
            _ => "Off",
        };
        let mut text = format!("🎚️ Sound filter: **{label}**. It starts with the next song.");
        if name != "off" && !self.smooth() {
            text.push_str(" Songs are only filtered when they are downloaded first, so turn on smooth playback in the music settings. Radio and live streams are never filtered.");
        } else if name != "off" {
            text.push_str(" Radio and live streams are never filtered.");
        }
        let mut out = private(text);
        out.extend(self.refresh(now));
        out
    }
    fn set_volume(&self, m: &Member, v: i64, now: i64) -> Vec<Action> {
        if !self.can_control(m, self.players.with(&self.key(), |p| p.now.clone()).as_ref()) {
            return private(
                "Only a DJ, or someone with Manage Channels, can change the volume while others are listening.",
            );
        }
        let v = v.clamp(0, 100);
        let _ = self.settings.set(self.guild, MODULE, "volume", &json!(v));
        let mut out = private(format!("🔊 Volume {v}%."));
        out.push(self.music(MusicCmd::Volume(v as u8)));
        out.extend(self.refresh(now));
        out
    }

    // The launcher's view and controls
    /// The player as the launcher shows it: what is playing, how far in, the queue and the switches.
    pub fn view(&self, now: i64) -> Value {
        let track = |t: &Track| json!({ "title": t.title, "artist": t.artist, "seconds": t.seconds, "by": t.by, "source": t.source, "art": t.cover() });
        let mut v = self.players.with(&self.key(), |p| {
            let gone = p.paused_ms + p.paused_at.map(|at| now - at).unwrap_or(0);
            // the clock starts when the voice layer says the song began
            let position = p.now.as_ref().filter(|_| p.started_ms > 0).map(|_| ((now - p.started_ms - gone) / 1000).max(0));
            json!({ "now": p.now.as_ref().map(track), "paused": p.paused_at.is_some(), "position": position, "repeat": p.repeat, "loading": p.loading, "in_voice": p.voice.is_some(),
                "queue": p.queue.iter().take(100).map(track).collect::<Vec<_>>(), "queue_total": p.queue.len() })
        });
        v["volume"] = json!(self.volume());
        v["filter"] = json!(self.filter());
        v
    }
    /// Does what a player button does, as the bot's owner. The first value is what to tell whoever pressed it,
    /// the rest is for Discord.
    pub fn from_launcher(&self, what: &str, arg: Option<i64>, now: i64) -> Result<(String, Vec<Action>), String> {
        let owner = self.dir.bot_owner().unwrap_or_else(|| "0".into());
        let me = Member {
            id: owner,
            name: "The launcher".into(),
            perms: MANAGE_CHANNELS | crate::perms::ADMINISTRATOR,
            ..Default::default()
        };
        let out = match what {
            "pause" | "skip" | "back" | "stop" | "repeat" | "shuffle" | "mix" => self.press(&me, what, now, false),
            "volume" => self.set_volume(&me, arg.ok_or("Say how loud: 0 to 100.")?, now),
            "filter" => self.set_filter(
                &me,
                ["off", "bassboost", "nightcore", "slowed"]
                    .get(arg.unwrap_or(0).max(0) as usize)
                    .copied()
                    .unwrap_or("off"),
                now,
            ),
            "remove" => {
                let n = arg.filter(|n| *n >= 1).ok_or("Say which song to remove.")? as usize;
                let gone = self
                    .players
                    .with(&self.key(), |p| if n <= p.queue.len() { Some(p.queue.remove(n - 1)) } else { None })
                    .ok_or("There is no song at that place in the queue.")?;
                let mut out = private(format!("Removed {} from the queue.", gone.title));
                out.extend(self.refresh(now));
                out
            }
            _ => return Err("That is not something the player can do from here.".into()),
        };
        let mut said = String::new();
        let mut rest = Vec::new();
        for a in out {
            match a {
                Action::Reply { card } if said.is_empty() => {
                    said = card.lines.join(" ");
                    if card.private && rest.is_empty() && said.starts_with("Only ") {
                        return Err(said);
                    }
                }
                Action::Reply { .. } | Action::Update { .. } | Action::FollowUp { .. } => {}
                other => rest.push(other),
            }
        }
        if said.starts_with("Nothing is playing") || said.starts_with("There's no song") {
            return Err(said);
        }
        Ok((if said.is_empty() { "Done.".into() } else { said }, rest))
    }

    fn media_prompt(&self, m: &Member) -> Vec<Action> {
        if self.dir.bot_owner().as_deref() != Some(m.id.as_str()) {
            return private("Only the bot's owner can turn media links on or off.");
        }
        let on = self.media_on();
        vec![Action::Reply { card: Card::new(Area::Music).title("🔗 Media links").line("Playing music from YouTube, SoundCloud and similar sites, and searching by name, uses a free program called **yt-dlp**, which Good Boy downloads the first time.")
            .line("⚠️ Those sites' terms of service forbid playing their audio through a bot. Turning this on is your decision, for this server only.")
            .line(format!("Media links are **{}** here.", if on { "on" } else { "off" }))
            .button(self.mu(if on { "mediaoff" } else { "mediaon" }), if on { "Turn them off" } else { "I understand, turn them on" }, if on { ButtonStyle::Danger } else { ButtonStyle::Primary }).private() }]
    }
    fn media_set(&self, m: &Member, on: bool, now: i64) -> Vec<Action> {
        if self.dir.bot_owner().as_deref() != Some(m.id.as_str()) {
            return private("Only the bot's owner can turn media links on or off.");
        }
        self.data().set("mediaLinks", &json!({ "on": on, "by": m.id, "at": now }));
        let mut out = vec![Action::Update {
            card: Card::new(Area::Music)
                .line(if on {
                    "🔗 Media links are **on** in this server. Getting yt-dlp ready…"
                } else {
                    "🔇 Media links are **off** in this server."
                })
                .private(),
        }];
        if on {
            out.push(self.music(MusicCmd::GetTools));
        }
        out.extend(self.refresh(now));
        out
    }

    fn playlists(&self) -> Vec<Value> {
        let mut all: Vec<Value> = self
            .data()
            .list("pl:")
            .into_iter()
            .map(|(_, v)| v)
            .filter(|p| p["id"].is_string() && p["tracks"].is_array())
            .collect();
        all.sort_by_key(|p| std::cmp::Reverse(p["updatedAt"].as_i64().unwrap_or(0)));
        all
    }
    fn pick_playlist(&self, m: &Member) -> Vec<Action> {
        let lists = self.playlists();
        if lists.is_empty() {
            return vec![Action::Reply {
                card: Card::new(Area::Music)
                    .title("🎶 Playlists")
                    .line("This server has no playlists yet. Make one, or queue some songs and save them with `/music playlist save`.")
                    .button(self.mu("plnewf"), "➕ New playlist", ButtonStyle::Primary)
                    .private(),
            }];
        }
        let options = lists
            .iter()
            .take(25)
            .map(|p| {
                (
                    short(
                        &format!(
                            "{} · {}{}",
                            p["name"].as_str().unwrap_or("Playlist"),
                            crate::card::count(p["tracks"].as_array().map_or(0, Vec::len) as i64, "song"),
                            if p["by"].as_str() == Some(m.id.as_str()) { " · Yours" } else { "" }
                        ),
                        100,
                    ),
                    p["id"].as_str().unwrap_or("").to_string(),
                    Some("🎶".to_string()),
                )
            })
            .collect();
        vec![Action::Reply {
            card: Card::new(Area::Music)
                .title("🎶 Playlists")
                .line("Pick one to see its songs. You can change the playlists you made.")
                .select(Select { id: self.mu("pl"), placeholder: "Choose a playlist".into(), min: 1, max: 1, options })
                .button(self.mu("plnewf"), "➕ New playlist", ButtonStyle::Primary)
                .private(),
        }]
    }
    /// A playlist's songs to pick from: one or more from the dropdown, or all of them (in order or shuffled). Long
    /// playlists are shown 25 songs at a time.
    fn song_picker(&self, m: &Member, id: &str, page: usize) -> Vec<Action> {
        let Some(pl) = self.data().get(&format!("pl:{id}")) else { return private("That playlist was deleted.") };
        let tracks: Vec<Track> = pl["tracks"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|t| serde_json::from_value::<Track>(t).ok())
            .collect();
        if tracks.is_empty() {
            let name = short(pl["name"].as_str().unwrap_or("Playlist"), 60);
            let mut card = Card::new(Area::Music).title(format!("🎶 {name}")).line("This playlist has no songs yet.");
            if self.can_edit_playlist(m, &pl) {
                card = self.edit_buttons(
                    card.line("Add one by name or link, or add the song that's playing."),
                    id,
                    0,
                    false,
                );
            }
            return vec![Action::Update { card: card.private() }];
        }
        let pages = tracks.len().div_ceil(PICK_PAGE);
        let page = page.min(pages - 1);
        let start = page * PICK_PAGE;
        let options: Vec<(String, String, Option<String>)> = tracks
            .iter()
            .enumerate()
            .skip(start)
            .take(PICK_PAGE)
            .map(|(i, t)| {
                let artist =
                    t.artist.as_deref().filter(|a| !a.is_empty()).map(|a| format!(" · {a}")).unwrap_or_default();
                (short(&format!("{}. {}{artist}", i + 1, t.title), 100), i.to_string(), None)
            })
            .collect();
        let name = short(pl["name"].as_str().unwrap_or("Playlist"), 60);
        let n = tracks.len();
        let mut card = Card::new(Area::Music)
            .title(format!("🎶 {name}"))
            .line(format!(
                "{} · Pick one or more songs to play, or play them all.{}",
                crate::card::count(n as i64, "song"),
                if pages > 1 { format!(" Page {} of {pages}.", page + 1) } else { String::new() }
            ))
            .picture(tracks.iter().find_map(|t| t.art.clone()))
            .select(Select {
                id: self.mu(&format!("pls:{id}")),
                placeholder: "Pick songs to play".into(),
                min: 1,
                max: options.len() as u8,
                options,
            })
            .button(self.mu(&format!("plall:{id}")), "▶ Play all", ButtonStyle::Primary)
            .button(self.mu(&format!("plshuf:{id}")), "🔀 Shuffle all", ButtonStyle::Plain);
        if page > 0 {
            card = card.button(self.mu(&format!("plpg:{id}:{}", page - 1)), "◀ Back", ButtonStyle::Plain);
        }
        if page + 1 < pages {
            card = card.button(self.mu(&format!("plpg:{id}:{}", page + 1)), "More ▶", ButtonStyle::Plain);
        }
        if self.can_edit_playlist(m, &pl) {
            card = self.edit_buttons(card, id, page, true);
        } else if let Some(who) = pl["byName"].as_str().filter(|n| !n.is_empty()) {
            card = card.line(format!("-# Made by {}", short(who, 40)));
        }
        vec![Action::Update { card: card.private() }]
    }
    /// The buttons that change a playlist, for the person who made it and for staff.
    fn edit_buttons(&self, card: Card, id: &str, page: usize, has_songs: bool) -> Card {
        let mut card = card.button(self.mu(&format!("pladdf:{id}")), "➕ Add a song", ButtonStyle::Good).button(
            self.mu(&format!("pladdnow:{id}")),
            "Add what's playing",
            ButtonStyle::Plain,
        );
        if has_songs {
            card = card.button(self.mu(&format!("plrmv:{id}:{page}")), "Take songs out", ButtonStyle::Plain);
        }
        card.button(self.mu(&format!("plrenf:{id}")), "Rename", ButtonStyle::Plain).button(
            self.mu(&format!("pldel:{id}")),
            "Delete",
            ButtonStyle::Danger,
        )
    }
    /// The person who made a playlist can change it, and so can staff (who may post the player) and the DJ role.
    fn can_edit_playlist(&self, m: &Member, pl: &Value) -> bool {
        pl["by"].as_str() == Some(m.id.as_str())
            || self.settings.text(self.guild, MODULE, "djRole").is_some_and(|r| m.roles.contains(&r))
            || m.perms & (MANAGE_CHANNELS | crate::perms::ADMINISTRATOR) != 0
            || crate::perms::allowed(
                self.db,
                self.guild,
                m,
                crate::perms::Perm { key: "music.player", level: crate::perms::Level::Moderator(None) },
            )
    }
    fn editable_playlist(&self, m: &Member, id: &str) -> Result<Value, Vec<Action>> {
        let Some(pl) = self.data().get(&format!("pl:{id}")).filter(|p| p["tracks"].is_array()) else {
            return Err(private("That playlist was deleted."));
        };
        if !self.can_edit_playlist(m, &pl) {
            return Err(private("Only the person who made this playlist, or staff, can change it."));
        }
        Ok(pl)
    }
    fn name_form(&self, id: String, title: &str, value: Option<String>) -> Vec<Action> {
        vec![Action::Form {
            id,
            title: title.into(),
            fields: vec![Field {
                id: "name".into(),
                label: "Playlist name".into(),
                long: false,
                required: true,
                max: 60,
                value,
                ..Default::default()
            }],
        }]
    }
    /// Presses on the playlist cards that change playlists. None when the press is something else.
    fn playlist_press(&self, ev: &ButtonEvent, rest: &str) -> Option<Vec<Action>> {
        let m = &ev.member;
        if rest == "plnewf" {
            return Some(self.name_form(self.mu("plnew"), "New playlist", None));
        }
        if rest == "pladdto" {
            // `/music playlist add` with more than one playlist: the one picked from the dropdown
            let id = ev.values.first().cloned().unwrap_or_default();
            let key = self.dk(&format!("plpending:{}", m.id));
            let song = self.data().get(&key).and_then(|v| v["song"].as_str().map(str::to_string)).unwrap_or_default();
            self.data().delete(&key);
            return Some(self.playlist_add(m, &id, &song, ev.at_ms));
        }
        if let Some(id) = rest.strip_prefix("pladdf:") {
            if let Err(no) = self.editable_playlist(m, id) {
                return Some(no);
            }
            return Some(vec![add_form(
                self.mu(&format!("pladd:{id}")),
                "Add a song to the playlist",
                self.uploads_on(),
            )]);
        }
        if let Some(id) = rest.strip_prefix("pladdnow:") {
            return Some(self.playlist_add(m, id, "", ev.at_ms));
        }
        if let Some(id) = rest.strip_prefix("plrenf:") {
            return Some(match self.editable_playlist(m, id) {
                Ok(pl) => self.name_form(
                    self.mu(&format!("plren:{id}")),
                    "Rename the playlist",
                    pl["name"].as_str().map(str::to_string),
                ),
                Err(no) => no,
            });
        }
        if let Some(r) = rest.strip_prefix("plrmv:") {
            let (id, page) = r.rsplit_once(':').unwrap_or((r, "0"));
            let pl = match self.editable_playlist(m, id) {
                Ok(pl) => pl,
                Err(no) => return Some(no),
            };
            let tracks: Vec<Track> = pl["tracks"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|t| serde_json::from_value::<Track>(t).ok())
                .collect();
            if tracks.is_empty() {
                return Some(private("That playlist is empty."));
            }
            let start = page.parse::<usize>().unwrap_or(0).min((tracks.len() - 1) / PICK_PAGE) * PICK_PAGE;
            let options: Vec<(String, String, Option<String>)> = tracks
                .iter()
                .enumerate()
                .skip(start)
                .take(PICK_PAGE)
                .map(|(i, t)| (short(&format!("{}. {}", i + 1, t.title), 100), i.to_string(), None))
                .collect();
            let max = options.len() as u8;
            return Some(vec![Action::Update {
                card: Card::new(Area::Music)
                    .title(format!("🎶 {}", short(pl["name"].as_str().unwrap_or("Playlist"), 60)))
                    .line("Pick the songs to take out of this playlist.")
                    .select(Select {
                        id: self.mu(&format!("plrm:{id}")),
                        placeholder: "Songs to take out".into(),
                        min: 1,
                        max,
                        options,
                    })
                    .button(self.mu(&format!("plpg:{id}:{}", start / PICK_PAGE)), "◀ Back", ButtonStyle::Plain)
                    .private(),
            }]);
        }
        if let Some(id) = rest.strip_prefix("plrm:") {
            let mut pl = match self.editable_playlist(m, id) {
                Ok(pl) => pl,
                Err(no) => return Some(no),
            };
            let picked: Vec<usize> = ev.values.iter().filter_map(|v| v.parse().ok()).collect();
            if let Some(list) = pl["tracks"].as_array_mut() {
                let mut k = 0;
                list.retain(|_| {
                    k += 1;
                    !picked.contains(&(k - 1))
                });
            }
            pl["updatedAt"] = json!(ev.at_ms);
            self.data().set(&format!("pl:{id}"), &pl);
            let mut out = self.song_picker(m, id, 0);
            if let Some(Action::Update { card }) = out.first_mut() {
                card.lines.insert(0, format!("Took out {}.", crate::card::count(picked.len() as i64, "song")));
            }
            return Some(out);
        }
        if let Some(id) = rest.strip_prefix("pldel:") {
            let pl = match self.editable_playlist(m, id) {
                Ok(pl) => pl,
                Err(no) => return Some(no),
            };
            return Some(vec![Action::Update {
                card: Card::new(Area::Music)
                    .title("Delete this playlist?")
                    .line(format!(
                        "**{}** and its {} will be gone for everyone. This can't be undone.",
                        short(pl["name"].as_str().unwrap_or("Playlist"), 60),
                        crate::card::count(pl["tracks"].as_array().map_or(0, Vec::len) as i64, "song")
                    ))
                    .button(self.mu(&format!("pldelok:{id}")), "Yes, delete it", ButtonStyle::Danger)
                    .button(self.mu(&format!("plpg:{id}:0")), "Keep it", ButtonStyle::Plain)
                    .private(),
            }]);
        }
        if let Some(id) = rest.strip_prefix("pldelok:") {
            let pl = match self.editable_playlist(m, id) {
                Ok(pl) => pl,
                Err(no) => return Some(no),
            };
            self.data().delete(&format!("pl:{id}"));
            return Some(vec![Action::Update {
                card: Card::new(Area::Music)
                    .line(format!("Deleted **{}**.", short(pl["name"].as_str().unwrap_or("Playlist"), 60)))
                    .private(),
            }]);
        }
        None
    }
    fn clean_playlist_name(raw: &str) -> String {
        raw.chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(60)
            .collect()
    }
    /// `/music playlist new` or the New playlist button: an empty playlist of the member's own.
    fn new_playlist(&self, m: &Member, name: &str, now: i64) -> Vec<Action> {
        let name = Self::clean_playlist_name(name);
        if name.is_empty() {
            return private("Give the playlist a name.");
        }
        let all = self.playlists();
        if all.len() >= MAX_PLAYLISTS {
            return private(format!("This server already has {MAX_PLAYLISTS} playlists. Delete one first."));
        }
        let staff = self.can_edit_playlist(m, &json!({}));
        if !staff && all.iter().filter(|p| p["by"].as_str() == Some(m.id.as_str())).count() >= MAX_OWN_PLAYLISTS {
            return private(format!("You can make up to {MAX_OWN_PLAYLISTS} playlists. Delete one of yours first."));
        }
        if all.iter().any(|p| p["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&name))) {
            return private(format!("There's already a playlist called **{name}**. Pick another name."));
        }
        let id: String = format!("{:x}", fastrand_u64()).chars().take(8).collect();
        self.data().set(&format!("pl:{id}"), &json!({ "id": id, "name": name, "by": m.id, "byName": m.name, "createdAt": now, "updatedAt": now, "tracks": [] }));
        let mut out = self.song_picker(m, &id, 0);
        if let Some(Action::Update { card }) = out.pop() {
            let mut card = card;
            card.lines.insert(0, format!("Made **{name}**."));
            out = vec![Action::Reply { card }];
        }
        out
    }
    fn rename_playlist(&self, m: &Member, id: &str, name: &str, now: i64) -> Vec<Action> {
        let mut pl = match self.editable_playlist(m, id) {
            Ok(pl) => pl,
            Err(no) => return no,
        };
        let name = Self::clean_playlist_name(name);
        if name.is_empty() {
            return private("Give the playlist a name.");
        }
        pl["name"] = json!(name);
        pl["updatedAt"] = json!(now);
        self.data().set(&format!("pl:{id}"), &pl);
        private(format!("Renamed it to **{name}**."))
    }
    /// `/music playlist add`: straight into the member's only playlist, or a dropdown to pick one of theirs.
    fn playlist_add_start(&self, m: &Member, song: &str, now: i64) -> Vec<Action> {
        let mine: Vec<Value> = self.playlists().into_iter().filter(|p| self.can_edit_playlist(m, p)).collect();
        match mine.len() {
            0 => vec![Action::Reply {
                card: Card::new(Area::Music)
                    .line("You don't have a playlist yet. Make one first, then add songs to it.")
                    .button(self.mu("plnewf"), "➕ New playlist", ButtonStyle::Primary)
                    .private(),
            }],
            1 => self.playlist_add(m, mine[0]["id"].as_str().unwrap_or(""), song, now),
            _ => {
                self.data().set(&self.dk(&format!("plpending:{}", m.id)), &json!({ "song": song.trim(), "at": now }));
                let options = mine
                    .iter()
                    .take(25)
                    .map(|p| {
                        (
                            short(p["name"].as_str().unwrap_or("Playlist"), 100),
                            p["id"].as_str().unwrap_or("").to_string(),
                            Some("🎶".to_string()),
                        )
                    })
                    .collect();
                vec![Action::Reply {
                    card: Card::new(Area::Music)
                        .line("Which playlist should it go in?")
                        .select(Select {
                            id: self.mu("pladdto"),
                            placeholder: "Choose a playlist".into(),
                            min: 1,
                            max: 1,
                            options,
                        })
                        .private(),
                }]
            }
        }
    }
    /// Adds a song to a playlist: by name or link (looked up first), or the song playing when `song` is empty.
    fn playlist_add(&self, m: &Member, id: &str, song: &str, now: i64) -> Vec<Action> {
        if let Err(no) = self.editable_playlist(m, id) {
            return no;
        }
        let q = song.trim();
        if q.is_empty() {
            let Some(t) = self.players.with(&self.key(), |p| p.now.clone()) else {
                return private("Nothing is playing. Type a song's name or a link instead.");
            };
            return self.put_in_playlist(&m.id, id, &[t], now);
        }
        let lower = q.to_lowercase();
        if let Some((name, url)) = stations(&self.settings.list(self.guild, MODULE, "stations"))
            .into_iter()
            .find(|(n, _)| n.to_lowercase() == lower)
        {
            let t = Track { title: name, source: "radio".into(), url: Some(url), ..Default::default() };
            return self.put_in_playlist(&m.id, id, &[t], now);
        }
        if audio_file_link(q) {
            let name = q.split(['?', '#']).next().unwrap_or(q).rsplit('/').next().unwrap_or("Song");
            let title = name.rsplit_once('.').map(|(a, _)| a).unwrap_or(name).replace("%20", " ");
            let site = q.split("//").nth(1).and_then(|r| r.split('/').next()).map(str::to_string);
            let t = Track {
                title: short(&title, 120),
                source: "link".into(),
                url: Some(q.to_string()),
                site,
                ..Default::default()
            };
            return self.put_in_playlist(&m.id, id, &[t], now);
        }
        if !self.media_on() {
            return private("Searching and links from YouTube, SoundCloud and similar sites are off in this server (those sites' terms forbid it). The bot's owner can turn them on with the 🔗 Media links button on the player. Links straight to an audio file, and the server's radio stations, always work.");
        }
        self.data().set(&self.dk(&format!("topl:{}", m.id)), &json!({ "id": id, "at": now }));
        let voice = self.dir.voice_of(self.guild, &m.id).unwrap_or_default();
        let mut out = private(format!("🔎 Looking up **{}** for the playlist…", short(q, 100)));
        out.push(self.music(MusicCmd::Resolve { query: q.to_string(), by: m.id.clone(), voice }));
        out
    }
    /// Puts found songs into a playlist (the first one only, for a search).
    fn put_in_playlist(&self, by: &str, id: &str, tracks: &[Track], now: i64) -> Vec<Action> {
        let Some(mut pl) = self.data().get(&format!("pl:{id}")).filter(|p| p["tracks"].is_array()) else {
            return private("That playlist was deleted.");
        };
        let keep: Vec<Value> = tracks.iter().filter_map(Track::savable).collect();
        if keep.is_empty() {
            return private("That song can't be kept in a playlist (uploaded songs are deleted once they play).");
        }
        let list = pl["tracks"].as_array_mut().expect("checked above");
        if list.len() >= MAX_PLAYLIST_SONGS {
            return private(format!("A playlist holds up to {MAX_PLAYLIST_SONGS} songs."));
        }
        let same = |a: &Value, b: &Value| a["title"] == b["title"] && a["url"] == b["url"] && a["page"] == b["page"];
        if list.iter().any(|t| same(t, &keep[0])) {
            return private(format!("{} is already in that playlist.", tracks[0].label()));
        }
        // an uploaded song is kept somewhere lasting first (Discord's link to an upload stops working)
        let upload = keep[0]["url"].as_str().filter(|u| crate::forms::is_upload(u)).map(str::to_string);
        if upload.is_some() && self.kept_uploads() >= MAX_KEPT_UPLOADS {
            return private(format!(
                "This server's playlists already hold {MAX_KEPT_UPLOADS} uploaded songs, the most they can keep. Take one out first."
            ));
        }
        let mut track_id = String::new();
        let room = MAX_PLAYLIST_SONGS - list.len();
        for mut t in keep.into_iter().take(room) {
            track_id = format!("{:x}", fastrand_u64()).chars().take(8).collect::<String>();
            t["id"] = json!(track_id);
            list.push(t);
        }
        pl["updatedAt"] = json!(now);
        self.data().set(&format!("pl:{id}"), &pl);
        let mut out = private(format!(
            "➕ Added {} to **{}**.",
            tracks[0].label(),
            short(pl["name"].as_str().unwrap_or("Playlist"), 60)
        ));
        if let Some(url) = upload {
            out.push(Action::HostPicture {
                user: by.to_string(),
                url,
                label: format!("{} (in the playlist {})", tracks[0].title, pl["name"].as_str().unwrap_or("Playlist")),
                note: format!("plsong:{id}:{track_id}"),
            });
        }
        out
    }
    /// Uploaded songs kept in this server's playlists.
    fn kept_uploads(&self) -> usize {
        self.playlists()
            .iter()
            .flat_map(|p| p["tracks"].as_array().cloned().unwrap_or_default())
            .filter(|t| t["credit"].as_str().is_some_and(|c| c.starts_with("Uploaded by")))
            .count()
    }
    /// An uploaded song put in a playlist was kept (`Action::HostPicture` with a `plsong:` note): its lasting link
    /// goes in place of the upload's, or the song comes out again when it could not be kept.
    pub fn song_kept(&self, note: &str, kept: Result<String, String>) -> Vec<Action> {
        let mut parts = note.trim_start_matches("plsong:").splitn(2, ':');
        let (id, track) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let Some(mut pl) = self.data().get(&format!("pl:{id}")).filter(|p| p["tracks"].is_array()) else {
            return Vec::new();
        };
        let list = pl["tracks"].as_array_mut().expect("checked above");
        let Some(k) = list.iter().position(|t| t["id"].as_str() == Some(track)) else { return Vec::new() };
        match kept {
            Ok(url) => list[k]["url"] = json!(url),
            Err(_) => {
                list.remove(k);
            }
        }
        self.data().set(&format!("pl:{id}"), &pl);
        Vec::new()
    }
    /// Queues a playlist: the picked songs (by their place in it), or all of them, shuffled when asked.
    fn play_playlist(&self, m: &Member, id: &str, picked: Option<Vec<usize>>, shuffle: bool, now: i64) -> Vec<Action> {
        let Some(pl) = self.data().get(&format!("pl:{id}")) else { return private("That playlist was deleted.") };
        let Some(voice) = self.dir.voice_of(self.guild, &m.id) else {
            return private("Join a voice channel first, then pick a playlist.");
        };
        let mut tracks: Vec<Track> = pl["tracks"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .filter(|(i, _)| picked.as_ref().is_none_or(|p| p.contains(i)))
            .filter_map(|(_, t)| serde_json::from_value::<Track>(t).ok())
            .filter(|t| t.source != "media" || self.media_on())
            .map(|mut t| {
                t.uid.clear();
                t
            })
            .collect();
        if shuffle {
            spread_shuffle(&mut tracks);
        }
        if tracks.is_empty() {
            return private("Nothing in that playlist can play here (its songs need media links, which are off).");
        }
        self.players.with(&self.key(), |p| {
            if p.now.is_none() {
                p.voice = Some(voice);
            }
        });
        let mut out = self.queue_found(&m.id, Ok(tracks), now);
        if let Some(Action::Reply { card }) = out.first_mut() {
            card.lines.insert(0, format!("🎶 **{}**", short(pl["name"].as_str().unwrap_or("Playlist"), 60)));
        }
        out
    }
    fn save(&self, m: &Member, name: &str, now: i64) -> Vec<Action> {
        let name: String = name
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(60)
            .collect();
        if name.is_empty() {
            return private("Give the playlist a name.");
        }
        let tracks: Vec<Value> = self.players.with(&self.key(), |p| {
            p.now.iter().chain(p.queue.iter()).filter_map(Track::savable).take(MAX_PLAYLIST_SONGS).collect()
        });
        if tracks.is_empty() {
            return private("The queue is empty, so there's nothing to save.");
        }
        if self.playlists().len() >= MAX_PLAYLISTS {
            return private(format!("This server already has {MAX_PLAYLISTS} playlists. Delete one first."));
        }
        let id: String = format!("{:x}", fastrand_u64()).chars().take(8).collect();
        let n = tracks.len();
        let tracks: Vec<Value> = tracks
            .into_iter()
            .map(|mut t| {
                t["id"] = json!(format!("{:x}", fastrand_u64()).chars().take(8).collect::<String>());
                t
            })
            .collect();
        self.data().set(&format!("pl:{id}"), &json!({ "id": id, "name": name, "by": m.id, "byName": m.name, "createdAt": now, "updatedAt": now, "tracks": tracks }));
        private(format!(
            "🎶 Saved **{name}** with {n} song{}. Play it any time with `/music playlists`.",
            if n == 1 { "" } else { "s" }
        ))
    }

    pub fn form(&self, ev: &FormEvent) -> Vec<Action> {
        let value = |k: &str| ev.values.get(k).map(String::as_str).unwrap_or("");
        let rest = ev.id.split_once(':').map(|(_, r)| r).unwrap_or("");
        if let Some((name, link, size)) = ev.files.get("file").and_then(|f| f.first()) {
            if *size > MAX_UPLOAD_BYTES {
                return private("That file is too big. Songs can be up to 25 MB.");
            }
            let playlist = rest.strip_prefix("pladd:");
            return self.ask_upload(&ev.member, link, Some((name.as_str(), playlist)), ev.at_ms);
        }
        if rest == "plnew" {
            return self.new_playlist(&ev.member, value("name"), ev.at_ms);
        }
        if let Some(id) = rest.strip_prefix("pladd:") {
            return self.playlist_add(&ev.member, id, value("song"), ev.at_ms);
        }
        if let Some(id) = rest.strip_prefix("plren:") {
            return self.rename_playlist(&ev.member, id, value("name"), ev.at_ms);
        }
        self.ask(&ev.member, value("song"))
    }

    /// The Discord layer's news about the song playing.
    pub fn heard(&self, what: Heard, now: i64) -> Vec<Action> {
        let autoplay = self.settings.bool(self.guild, MODULE, "autoplay");
        let mut out = Vec::new();
        if what == Heard::Left {
            let had = self.players.with(&self.key(), |p| {
                let had = p.now.is_some() || !p.queue.is_empty();
                if let Some(t) = p.now.take() {
                    p.history.push(t);
                }
                if p.history.len() > 20 {
                    p.history.remove(0);
                }
                p.queue.clear();
                p.voice = None;
                p.paused_at = None;
                p.loading = false;
                p.idle_since = None;
                had
            });
            if had {
                if let Some(c) = self.player_place() {
                    out.push(Action::Flash {
                        channel: c,
                        card: Card::new(Area::Music)
                            .line("👋 I was disconnected from voice, so the queue was cleared."),
                        ping: Vec::new(),
                        after_secs: 60,
                    });
                }
            }
            out.extend(self.refresh(now));
            return out;
        }
        if let Heard::Moved(ch) = &what {
            self.players.with(&self.key(), |p| p.voice = Some(ch.clone()));
            return self.refresh(now);
        }
        if let Heard::Found { uid, page, art } = &what {
            let changed = self.players.with(&self.key(), |p| {
                let Some(t) = p.now.iter_mut().chain(p.queue.iter_mut()).find(|t| &t.uid == uid) else { return false };
                let before = t.cover();
                if t.page.is_none() {
                    t.page = page.clone().filter(|pg| pg.starts_with("https://"));
                }
                if t.cover().is_none() {
                    t.art = art.as_deref().and_then(safe_art);
                }
                t.cover() != before
            });
            return if changed { self.refresh(now) } else { Vec::new() };
        }
        let mut resume_seek = None;
        let next = self.players.with(&self.key(), |p| {
            let current = p.now.as_ref().map(|t| t.uid.clone());
            match &what {
                Heard::Started(uid) if current.as_deref() == Some(uid.as_str()) => {
                    p.loading = false;
                    p.started_ms = now;
                    p.paused_ms = 0;
                    p.radio_tries = 0;
                    if let Some(at) = p.resume_at.take() {
                        p.started_ms = now - at as i64 * 1000;
                        resume_seek = Some(at);
                    }
                    if let Some(t) = &p.now {
                        self.db.seen().note(
                            self.guild,
                            "music",
                            &format!(
                                "Now playing: {} (added by {})",
                                short(&t.title, 100),
                                self.db.seen().name_or(self.guild, &t.by)
                            ),
                        );
                    }
                    None
                }
                Heard::Ended(uid) | Heard::Failed(uid, _) if current.as_deref() == Some(uid.as_str()) => {
                    let done = p.now.take().unwrap();
                    p.loading = false;
                    let failed = matches!(what, Heard::Failed(..));
                    // a radio station never finishes: when its stream drops, pick it up again (a few times) before giving up
                    if done.source == "radio" && p.radio_tries < RADIO_RETRIES {
                        p.radio_tries += 1;
                        let mut again = done.clone();
                        again.uid = format!("{:x}", fastrand_u64());
                        p.queue.insert(0, again);
                        return Some((done, false));
                    }
                    if !failed {
                        match p.repeat {
                            "one" => p.queue.insert(0, done.clone()),
                            "all" if p.shuffle => {
                                let at = below(p.queue.len() + 1);
                                p.queue.insert(at, done.clone());
                            }
                            "all" => p.queue.push(done.clone()),
                            _ => {}
                        }
                    }
                    p.history.push(done.clone());
                    if p.history.len() > 20 {
                        p.history.remove(0);
                    }
                    // autoplay: the queue ran out, so a song played earlier comes round again (never the one that just ended)
                    if !failed && p.queue.is_empty() && autoplay {
                        let same = |a: &Track, b: &Track| a.title == b.title && a.url == b.url && a.page == b.page;
                        let pool: Vec<Track> = p.history.iter().filter(|h| !same(h, &done)).cloned().collect();
                        if !pool.is_empty() {
                            let mut pick = pool[below(pool.len())].clone();
                            pick.uid = format!("{:x}", fastrand_u64());
                            p.queue.push(pick);
                        }
                    }
                    if p.queue.is_empty() {
                        p.idle_since = Some(now);
                    }
                    Some((done, failed))
                }
                _ => None,
            }
        });
        if let Some((done, true)) = &next {
            if let (Heard::Failed(_, why), Some(c)) = (&what, self.player_place()) {
                // the notice takes itself down after a while, so old problems don't pile up in the channel
                let why = why.strip_prefix("Couldn't play that link. ").unwrap_or(why);
                let mut chars = why.chars();
                let why: String = chars.next().map(|f| f.to_uppercase().chain(chars).collect()).unwrap_or_default();
                let why = if why.ends_with(['.', '!', '?', ')']) { why } else { format!("{why}.") };
                out.push(Action::Flash {
                    channel: c,
                    card: Card::new(Area::Music).line(format!(
                        "⚠️ Couldn't play {}. {}",
                        done.label(),
                        short(&why, 300)
                    )),
                    ping: Vec::new(),
                    after_secs: 30,
                });
            }
        }
        if let Some(at) = resume_seek {
            out.push(self.music(MusicCmd::Seek(at)));
        }
        if next.is_some() {
            out.extend(self.players.with(&self.key(), |p| self.kick(p, now)));
        }
        out.extend(self.refresh(now));
        out
    }
    /// Writes down what's playing and what's next (every half minute while music plays), so it can carry on after a
    /// restart. Forgotten once nothing is left.
    fn save_queue(&self, now: i64) {
        let snap = self.players.with(&self.key(), |p| {
            let busy = p.now.is_some() || !p.queue.is_empty();
            if busy && now - p.saved_ms < 30_000 { return None; }
            p.saved_ms = now;
            Some(busy.then(|| {
                let at = p.now.as_ref().filter(|t| t.source != "radio").map(|_| ((p.paused_at.unwrap_or(now) - p.started_ms - p.paused_ms).max(0) / 1000) as u64).unwrap_or(0);
                json!({ "voice": p.voice, "now": p.now, "queue": p.queue, "at": at, "repeat": p.repeat, "shuffle": p.shuffle, "savedAt": now })
            }))
        });
        match snap {
            Some(Some(v)) => self.data().set(&self.dk("resume"), &v),
            Some(None) if self.data().get(&self.dk("resume")).is_some() => self.data().delete(&self.dk("resume")),
            Some(None) => {}
            None => {}
        }
    }
    /// After a restart: the music carries on where it stopped, if that was in the last 20 minutes.
    pub fn resume(&self, now: i64) -> Vec<Action> {
        let Some(saved) = self.data().get(&self.dk("resume")) else { return Vec::new() };
        self.data().delete(&self.dk("resume"));
        if !self.settings.bool(self.guild, MODULE, "resumeAfterRestart")
            || now - saved["savedAt"].as_i64().unwrap_or(0) > 20 * 60_000
        {
            return Vec::new();
        }
        let Some(voice) = saved["voice"].as_str().map(str::to_string) else { return Vec::new() };
        let mut queue: Vec<Track> = serde_json::from_value(saved["queue"].clone()).unwrap_or_default();
        let first: Option<Track> = serde_json::from_value(saved["now"].clone()).ok().flatten();
        let at = saved["at"].as_u64().unwrap_or(0);
        if let Some(t) = first {
            queue.insert(0, t);
        }
        if queue.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<Action> = self.players.with(&self.key(), |p| {
            p.voice = Some(voice);
            p.queue = queue;
            p.repeat = match saved["repeat"].as_str() {
                Some("one") => "one",
                Some("all") => "all",
                _ => "off",
            };
            p.shuffle = saved["shuffle"] == true;
            p.resume_at = (at > 5).then_some(at);
            self.kick(p, now).into_iter().collect()
        });
        out.extend(self.refresh(now));
        out
    }
    /// A message in the song request channel: the song is looked up and queued, and the message gets a 🎵 (or a ❌ and
    /// the reason, when it can't be).
    pub fn on_request(&self, ev: &crate::MessageEvent) -> Vec<Action> {
        if ev.author.bot
            || self.settings.text(self.guild, MODULE, "requestChannel").as_deref() != Some(ev.place.channel.as_str())
            || ev.text.trim().is_empty()
        {
            return Vec::new();
        }
        let got = self.ask(&ev.author, &ev.text);
        let worked = got.iter().any(|a| matches!(a, Action::Music { .. }));
        let mut out: Vec<Action> = Vec::new();
        out.push(Action::React {
            channel: ev.place.channel.clone(),
            message: ev.id.clone(),
            emoji: if worked { "🎵" } else { "❌" }.into(),
        });
        for a in got {
            match a {
                Action::Reply { card } if !worked => out.push(Action::Send {
                    channel: ev.place.channel.clone(),
                    card: Card::new(Area::Music).line(format!("<@{}> {}", ev.author.id, card.lines.join(" "))),
                    ping: vec![ev.author.id.clone()],
                    roles: Vec::new(),
                }),
                Action::Reply { .. } => {}
                other => out.push(other),
            }
        }
        out
    }
    /// The player message is up.
    pub fn posted(&self, note: &str, message: &str) {
        if note == "music-player" {
            if let Some(channel) =
                self.data().get(&self.dk("player-pending")).and_then(|c| c.as_str().map(str::to_string))
            {
                self.data().set(&self.dk("player"), &json!({ "channelId": channel, "messageId": message }));
            }
        }
    }
    /// Every few seconds while music plays: the progress bar moves, and an empty voice channel is left after a while.
    pub fn tick(&self, now: i64) -> Vec<Action> {
        let idle = self.settings.int(self.guild, MODULE, "idleMinutes") * 60_000;
        let stay = self.settings.bool(self.guild, MODULE, "stay");
        let (playing, leave) = self.players.with(&self.key(), |p| {
            let leave = !stay && p.now.is_none() && p.voice.is_some() && p.idle_since.is_some_and(|t| now - t >= idle);
            if leave {
                p.voice = None;
                p.idle_since = None;
            }
            (p.now.is_some() && p.paused_at.is_none(), leave)
        });
        self.save_queue(now);
        let mut out = Vec::new();
        if leave {
            out.push(self.music(MusicCmd::Leave));
        }
        if playing || leave {
            out.extend(self.refresh(now));
        }
        out
    }
    /// Lyrics found (or not), as the card the person who asked will see.
    pub fn lyrics_card(title: &str, found: Result<String, String>) -> Card {
        match found {
            Ok(words) => {
                let text = words.trim();
                let cut = text.chars().count() > 3600;
                Card::new(Area::Music)
                    .title(format!("🎤 {}", short(title, 100)))
                    .line(short(text, 3600))
                    .line(if cut {
                        "-# The words are longer than Discord shows. Lyrics from LRCLIB."
                    } else {
                        "-# Lyrics from LRCLIB."
                    })
                    .private()
            }
            Err(why) => Card::new(Area::Music).line(format!("🎤 {why}")).private(),
        }
    }
}

/// The ways to ask a lyrics site for a song, best first: (artist, song name). Video titles carry a lot besides the
/// song ("lil ricefield - TRAPANESE ft. seiji oda (Official Music Video)"), and the artist a site gives is often the
/// channel that uploaded it, so the artist in the title is tried first, then the given one, then the song alone.
pub fn lyric_searches(title: &str, artist: Option<&str>) -> Vec<(Option<String>, String)> {
    fn tidy(s: &str) -> String {
        let mut t = s.to_string();
        // everything in brackets: (Official Video), [Lyrics], 【MV】
        for (open, close) in [('(', ')'), ('[', ']'), ('【', '】'), ('{', '}')] {
            while let (Some(a), Some(b)) = (t.find(open), t.find(close)) {
                if b <= a {
                    break;
                }
                t.replace_range(a..b + close.len_utf8(), " ");
            }
        }
        // "| Official Audio", "// 2024"
        t = t.split(['|', '｜']).next().unwrap_or("").to_string();
        if let Some(i) = t.find(" // ") {
            t.truncate(i);
        }
        let lower = t.to_lowercase();
        // featured artists and the words videos add
        let mut cut = t.len();
        for w in [" ft. ", " ft ", " feat. ", " feat ", " featuring ", " prod. ", " prod by ", " w/ "] {
            if let Some(i) = lower.find(w) {
                cut = cut.min(i);
            }
        }
        t.truncate(cut);
        let mut out = t.clone();
        for w in [
            "official music video",
            "official video",
            "official audio",
            "official lyric video",
            "lyric video",
            "lyrics",
            "music video",
            "visualizer",
            "audio",
            "hd",
            "4k",
        ] {
            let low = out.to_lowercase();
            if low.ends_with(w) && low.len() > w.len() + 1 {
                out.truncate(out.len() - w.len());
            }
        }
        out.trim_matches(|c: char| c.is_whitespace() || "-–—:\"'“”".contains(c))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
    let channel = artist.map(|a| {
        let a = a.trim();
        let a = a.strip_suffix(" - Topic").unwrap_or(a);
        let a = a.strip_suffix("VEVO").unwrap_or(a);
        a.trim().to_string()
    });
    let mut out: Vec<(Option<String>, String)> = Vec::new();
    let mut push = |a: Option<String>, t: String| {
        let a = a.filter(|a| !a.is_empty());
        if !t.is_empty() && !out.iter().any(|(x, y)| x == &a && y.eq_ignore_ascii_case(&t)) {
            out.push((a, t));
        }
    };
    let split = [" - ", " – ", " — ", " -- "].iter().find_map(|d| title.split_once(d));
    match split {
        Some((a, song)) => {
            let (a, song) = (tidy(a), tidy(song));
            push(Some(a.clone()), song.clone());
            // "Song - Artist" happens too
            push(Some(song.clone()), a.clone());
            push(channel.clone(), song.clone());
            push(None, format!("{a} {song}"));
            push(None, song);
        }
        None => {
            let song = tidy(title);
            push(channel.clone(), song.clone());
            push(None, song);
        }
    }
    out
}
/// Cover pictures a song may show: only these picture servers (the same list Good Boy 3 allows).
pub const ART_HOSTS: &[&str] = &[
    "i.ytimg.com",
    "i1.sndcdn.com",
    "usercontent.jamendo.com",
    "i.scdn.co",
    "mosaic.scdn.co",
    "image-cdn-ak.spotifycdn.com",
    "image-cdn-fa.spotifycdn.com",
    "e-cdns-images.dzcdn.net",
    "cdn-images.dzcdn.net",
    "cdns-images.dzcdn.net",
    "is1-ssl.mzstatic.com",
    "is2-ssl.mzstatic.com",
    "is3-ssl.mzstatic.com",
    "is4-ssl.mzstatic.com",
    "is5-ssl.mzstatic.com",
    "resources.tidal.com",
    "f4.bcbits.com",
];
pub fn safe_art(raw: &str) -> Option<String> {
    let rest = raw.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    (ART_HOSTS.contains(&host) && !raw.contains(char::is_whitespace)).then(|| raw.chars().take(500).collect())
}
/// What a helper music bot is called: the main bot's name and "Music" ("Good Boy Music"), and once there is more
/// than one, numbered by its place ("Good Boy Music 1", "Good Boy Music 2"). Discord names are 2 to 32 characters,
/// so a long main name is cut to fit.
pub fn music_bot_name(main: &str, place: usize, helpers: usize) -> String {
    let tail = if helpers > 1 { format!(" Music {place}") } else { " Music".to_string() };
    let base: String = main.trim().chars().take(32usize.saturating_sub(tail.chars().count())).collect();
    let base = base.trim_end();
    if base.is_empty() {
        format!("Good Boy{tail}")
    } else {
        format!("{base}{tail}")
    }
}
/// A YouTube video's id from its address (watch?v=, youtu.be/, shorts/ or music.youtube.com).
pub fn youtube_id(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.trim_start_matches("www.").trim_start_matches("m.");
    let id = match host {
        "youtu.be" => path.split(['?', '#', '/']).next(),
        "youtube.com" | "music.youtube.com" => {
            if let Some(after) = path.strip_prefix("shorts/").or_else(|| path.strip_prefix("embed/")) {
                after.split(['?', '#', '/']).next()
            } else {
                path.split_once('?').and_then(|(_, q)| q.split('&').find_map(|kv| kv.strip_prefix("v=")))
            }
        }
        _ => None,
    }?;
    let ok = (1..=32).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| id.to_string())
}
/// The longest song that can be queued.
pub const MAX_SECONDS: i64 = 3 * 3600;

/// Songs from what yt-dlp says about a link, a playlist or a search (its `-J` output). The song's own page is kept,
/// not the audio's address, because those addresses expire: the audio is fetched again when the song starts.
pub fn tracks_from_ytdlp(j: &Value, most: usize) -> Result<Vec<Track>, String> {
    let text = |v: &Value, keys: &[&str]| {
        keys.iter().find_map(|k| v[*k].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string))
    };
    // YouTube's own lists and searches are named YoutubeTab, YoutubeSearch and so on
    let youtube = |s: &str| s.to_ascii_lowercase().starts_with("youtube");
    let one = |e: &Value, site_of_list: Option<&str>| -> Option<Track> {
        if e.is_null()
            || e["is_live"] == true
            || e["live_status"].as_str().is_some_and(|s| s.contains("live") && s != "was_live")
        {
            return None;
        }
        let id = e["id"].as_str();
        let page = text(e, &["webpage_url", "original_url"])
            .or_else(|| e["url"].as_str().filter(|u| u.starts_with("https://")).map(str::to_string))
            .or_else(|| {
                id.filter(|_| site_of_list.is_some_and(youtube))
                    .map(|id| format!("https://www.youtube.com/watch?v={id}"))
            })?;
        if !page.starts_with("https://") && !page.starts_with("http://") {
            return None;
        }
        let seconds = e["duration"].as_f64().map(|d| d.round() as i64).filter(|d| *d > 0);
        if seconds.is_some_and(|s| s > MAX_SECONDS) {
            return None;
        }
        let site = text(e, &["extractor_key", "ie_key", "extractor"])
            .or_else(|| site_of_list.map(str::to_string))
            .map(|s| s.split(':').next().unwrap_or("").to_string())
            .map(|s| if youtube(&s) { "Youtube".to_string() } else { s })
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("generic"));
        // A YouTube video's own cover is asked for by its id: the "best" one yt-dlp lists (maxresdefault) is
        // missing for many music uploads, and Discord then shows no picture at all. hqdefault is always there.
        let yt_id =
            id.map(str::to_string).or_else(|| youtube_id(&page)).filter(|_| site.as_deref().is_some_and(youtube));
        let art = yt_id
            .and_then(|id| safe_art(&format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")))
            .or_else(|| e["thumbnail"].as_str().and_then(safe_art))
            .or_else(|| {
                e["thumbnails"].as_array().and_then(|list| {
                    let mut l: Vec<&Value> = list.iter().collect();
                    l.sort_by_key(|t| std::cmp::Reverse(t["width"].as_i64().unwrap_or(0)));
                    l.into_iter().find_map(|t| t["url"].as_str().and_then(safe_art))
                })
            });
        Some(Track {
            title: short(&text(e, &["track", "title"]).unwrap_or_else(|| "Song".into()), 200),
            artist: text(e, &["artist", "uploader", "channel"]).map(|a| short(&a, 100)),
            seconds,
            source: "media".into(),
            page: Some(page),
            site,
            art,
            ..Default::default()
        })
    };
    match j["entries"].as_array() {
        Some(list) => {
            let site = text(j, &["extractor_key", "extractor"]).map(|s| s.split(':').next().unwrap_or("").to_string());
            let tracks: Vec<Track> = list.iter().filter_map(|e| one(e, site.as_deref())).take(most).collect();
            if tracks.is_empty() {
                Err("Nothing that can be played was found for that.".into())
            } else {
                Ok(tracks)
            }
        }
        None => {
            if j["is_live"] == true {
                return Err("Live streams can't be played. Add it as a radio station instead.".into());
            }
            if j["duration"].as_f64().is_some_and(|d| d as i64 > MAX_SECONDS) {
                return Err("That's too long (over 3 hours).".into());
            }
            one(j, None).map(|t| vec![t]).ok_or_else(|| "That link can't be played.".into())
        }
    }
}
/// yt-dlp's complaint, in plain words.
pub fn ytdlp_refusal(err: &str) -> String {
    let e = err.to_lowercase();
    let why = if e.contains("unsupported url") {
        "That site isn't supported."
    } else if e.contains("not a bot") || e.contains("429") || e.contains("too many requests") {
        "The site is asking this computer to slow down. Try again in a few minutes."
    } else if e.contains("timed out") || e.contains("connection") || e.contains("network") || e.contains("resolve") {
        "The connection dropped. Check the internet on the bot's computer and try again."
    } else if e.contains("private") || e.contains("unavailable") || e.contains("removed") {
        "That video is private or was removed."
    } else if e.contains("sign in") || e.contains("age") {
        "That one needs signing in (age-restricted or members only)."
    } else {
        "It might be blocked right now; sites change often."
    };
    format!("Couldn't play that link. {why}")
}

/// A fast, good-enough random number for ids and shuffling.
fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}
/// A random number from the computer's own source of randomness (what passwords use), so every shuffle is new.
pub(crate) fn fastrand_u64() -> u64 {
    let mut b = [0u8; 8];
    if getrandom::getrandom(&mut b).is_err() {
        use std::hash::{BuildHasher, Hasher};
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0),
        );
        return h.finish();
    }
    u64::from_le_bytes(b)
}
/// A fair pick from 0 to n - 1 (no lean toward the low numbers).
fn below(n: usize) -> usize {
    if n <= 1 {
        return 0;
    }
    let n = n as u64;
    let zone = u64::MAX - u64::MAX % n;
    loop {
        let r = fastrand_u64();
        if r < zone {
            return (r % n) as usize;
        }
    }
}
/// Mixes songs up the way people expect a shuffle to sound: in a random order, with each artist's songs spread
/// out rather than bunched together (a plain random order often plays the same artist twice in a row). Each
/// artist's songs are spaced evenly through the list from a random start, then a little jitter keeps it from
/// feeling like a pattern.
pub fn spread_shuffle(songs: &mut Vec<Track>) {
    let n = songs.len();
    if n < 2 {
        return;
    }
    let who = |t: &Track| t.artist.as_deref().unwrap_or(&t.by).trim().to_lowercase();
    let mut groups: Vec<(String, Vec<Track>)> = Vec::new();
    for t in songs.drain(..) {
        let k = who(&t);
        match groups.iter_mut().find(|g| g.0 == k) {
            Some(g) => g.1.push(t),
            None => groups.push((k, vec![t])),
        }
    }
    let mut placed: Vec<(f64, Track)> = Vec::with_capacity(n);
    for (_, mut list) in groups {
        for k in (1..list.len()).rev() {
            list.swap(k, below(k + 1));
        }
        let m = list.len() as f64;
        let start = below(1_000_000) as f64 / 1_000_000.0 / m;
        for (i, t) in list.into_iter().enumerate() {
            let jitter = (below(1_000_000) as f64 / 1_000_000.0 - 0.5) * 0.2 / m;
            placed.push((start + i as f64 / m + jitter, t));
        }
    }
    placed.sort_by(|a, b| a.0.total_cmp(&b.0));
    songs.extend(placed.into_iter().map(|(_, t)| t));
}

#[cfg(test)]
mod lyric_tests {
    use super::*;
    #[test]
    fn video_titles_become_lyric_searches() {
        let s = lyric_searches("lil ricefield - TRAPANESE ft. seiji oda (Official Music Video)", Some("Kai Oda"));
        assert_eq!(s[0], (Some("lil ricefield".to_string()), "TRAPANESE".to_string()));
        assert!(s.contains(&(Some("Kai Oda".to_string()), "TRAPANESE".to_string())));
        assert!(s.contains(&(None, "TRAPANESE".to_string())));
        let s = lyric_searches("Bohemian Rhapsody [Remastered 2011] | Queen Official", Some("Queen - Topic"));
        assert_eq!(s[0], (Some("Queen".to_string()), "Bohemian Rhapsody".to_string()));
        let s = lyric_searches(
            "Rick Astley - Never Gonna Give You Up (Official Video) (4K Remaster)",
            Some("RickAstleyVEVO"),
        );
        assert_eq!(s[0], (Some("Rick Astley".to_string()), "Never Gonna Give You Up".to_string()));
        assert!(s.contains(&(Some("RickAstley".to_string()), "Never Gonna Give You Up".to_string())));
        let s = lyric_searches("Song Name Official Lyric Video", None);
        assert_eq!(s[0], (None, "Song Name".to_string()));
    }
}
