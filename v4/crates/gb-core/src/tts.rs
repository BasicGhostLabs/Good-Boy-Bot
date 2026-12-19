//! The voice module: text-to-speech in voice channels with a queue (messages never overlap), auto-leave, natural
//! voices each member can pick, spoken nicknames, a pronunciation list, the voice channel's own chat (and a "no mic"
//! channel) read aloud for people who are in voice but don't want to talk, joins and leaves said out loud, and a
//! command that tests every step. The queue and the rules live here; the Discord layer makes the speech (natural
//! voices that run on the bot's computer, with Windows' own voices or Google's as a backup) and plays it, and says
//! when each message ended or failed.

use crate::bot::{CommandSpec, Directory, Opt, Sub, Takes};
use crate::perms::{self, Level, Perm};
use crate::settings::Fallback;
use crate::store::Data;
use crate::{Action, Area, Card, CommandEvent, Db, Def, Kind, MessageEvent, Settings};
use regex::Regex;
use serde_json::json;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

pub const MODULE: &str = "voice";
pub const USE: Perm = Perm { key: "voice.use", level: Level::Everyone };
pub const CONTROL: Perm = Perm { key: "voice.control", level: Level::Moderator(None) };
pub const LANGS: &[&str] = &[
    "en", "es", "fr", "de", "it", "pt", "ru", "ja", "ko", "zh-CN", "hi", "ar", "nl", "pl", "tr", "sv", "da", "fi",
    "cs", "el", "id", "th", "vi", "uk", "ro",
];
const LANG_CHOICES: &[(&str, &str)] = &[
    ("en", "en"),
    ("es", "es"),
    ("fr", "fr"),
    ("de", "de"),
    ("it", "it"),
    ("pt", "pt"),
    ("ru", "ru"),
    ("ja", "ja"),
    ("ko", "ko"),
    ("zh-CN", "zh-CN"),
    ("hi", "hi"),
    ("ar", "ar"),
    ("nl", "nl"),
    ("pl", "pl"),
    ("tr", "tr"),
    ("sv", "sv"),
    ("da", "da"),
    ("fi", "fi"),
    ("cs", "cs"),
    ("el", "el"),
    ("id", "id"),
    ("th", "th"),
    ("vi", "vi"),
    ("uk", "uk"),
    ("ro", "ro"),
];
/// One natural voice: what people see (also what is saved), where its files are in the voice library, its language,
/// and the credit its recordings' license asks for. Only voices whose whole training chain allows commercial use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NaturalVoice {
    pub label: &'static str,
    pub path: &'static str,
    pub lang: &'static str,
    pub credit: Option<&'static str>,
}
const fn nv(label: &'static str, path: &'static str, lang: &'static str, credit: Option<&'static str>) -> NaturalVoice {
    NaturalVoice { label, path, lang, credit }
}
pub const NATURAL: &[NaturalVoice] = &[
    nv("Kristin (American woman)", "en/en_US/kristin/medium/en_US-kristin-medium", "en", None),
    nv("Kathleen (American woman)", "en/en_US/kathleen/medium/en_US-kathleen-medium", "en", None),
    nv("Linda (American woman)", "en/en_US/ljspeech/high/en_US-ljspeech-high", "en", None),
    nv("John (American man)", "en/en_US/john/medium/en_US-john-medium", "en", None),
    nv("Norman (American man)", "en/en_US/norman/medium/en_US-norman-medium", "en", None),
    nv("Joe (American man)", "en/en_US/joe/medium/en_US-joe-medium", "en", None),
    nv("Mike (American man)", "en/en_US/mike/medium/en_US-mike-medium", "en", None),
    nv("Cori (British woman)", "en/en_GB/cori/high/en_GB-cori-high", "en", None),
    nv(
        "Jenny (Dioco) (British woman)",
        "en/en_GB/jenny_dioco/medium/en_GB-jenny_dioco-medium",
        "en",
        Some("Jenny (Dioco) voice by Dioco"),
    ),
    nv(
        "Alba (Scottish woman)",
        "en/en_GB/alba/medium/en_GB-alba-medium",
        "en",
        Some("Alba voice: recordings CC BY 4.0, Hi-Fi TTS (OpenSLR 109)"),
    ),
    nv("Thorsten (German man)", "de/de_DE/thorsten/medium/de_DE-thorsten-medium", "de", None),
    nv(
        "Siwis (French woman)",
        "fr/fr_FR/siwis/medium/fr_FR-siwis-medium",
        "fr",
        Some("Siwis voice: recordings CC BY 4.0, SIWIS French Speech Synthesis Database"),
    ),
    nv("Davefx (Spanish man)", "es/es_ES/davefx/medium/es_ES-davefx-medium", "es", None),
    nv("Paola (Italian woman)", "it/it_IT/paola/medium/it_IT-paola-medium", "it", None),
    nv("Faber (Brazilian Portuguese man)", "pt/pt_BR/faber/medium/pt_BR-faber-medium", "pt", None),
    nv("Dmitri (Russian man)", "ru/ru_RU/dmitri/medium/ru_RU-dmitri-medium", "ru", None),
    nv("Gosia (Polish woman)", "pl/pl_PL/gosia/medium/pl_PL-gosia-medium", "pl", None),
    nv("Pim (Dutch)", "nl/nl_NL/pim/medium/nl_NL-pim-medium", "nl", None),
    nv("Nathalie (Flemish woman)", "nl/nl_BE/nathalie/medium/nl_BE-nathalie-medium", "nl", None),
    nv("NST (Swedish)", "sv/sv_SE/nst/medium/sv_SE-nst-medium", "sv", None),
    nv("Chaowen (Chinese)", "zh/zh_CN/chaowen/medium/zh_CN-chaowen-medium", "zh-CN", None),
];
pub const DEFAULT_VOICE: &str = "Kristin (American woman)";
const VOICE_LABELS: &[&str] = &[
    "Kristin (American woman)",
    "Kathleen (American woman)",
    "Linda (American woman)",
    "John (American man)",
    "Norman (American man)",
    "Joe (American man)",
    "Mike (American man)",
    "Cori (British woman)",
    "Jenny (Dioco) (British woman)",
    "Alba (Scottish woman)",
    "Thorsten (German man)",
    "Siwis (French woman)",
    "Davefx (Spanish man)",
    "Paola (Italian woman)",
    "Faber (Brazilian Portuguese man)",
    "Dmitri (Russian man)",
    "Gosia (Polish woman)",
    "Pim (Dutch)",
    "Nathalie (Flemish woman)",
    "NST (Swedish)",
    "Chaowen (Chinese)",
];
const VOICE_CHOICES: &[(&str, &str)] = &[
    ("Kristin (American woman)", "Kristin (American woman)"),
    ("Kathleen (American woman)", "Kathleen (American woman)"),
    ("Linda (American woman)", "Linda (American woman)"),
    ("John (American man)", "John (American man)"),
    ("Norman (American man)", "Norman (American man)"),
    ("Joe (American man)", "Joe (American man)"),
    ("Mike (American man)", "Mike (American man)"),
    ("Cori (British woman)", "Cori (British woman)"),
    ("Jenny (Dioco) (British woman)", "Jenny (Dioco) (British woman)"),
    ("Alba (Scottish woman)", "Alba (Scottish woman)"),
    ("Thorsten (German man)", "Thorsten (German man)"),
    ("Siwis (French woman)", "Siwis (French woman)"),
    ("Davefx (Spanish man)", "Davefx (Spanish man)"),
    ("Paola (Italian woman)", "Paola (Italian woman)"),
    ("Faber (Brazilian Portuguese man)", "Faber (Brazilian Portuguese man)"),
    ("Dmitri (Russian man)", "Dmitri (Russian man)"),
    ("Gosia (Polish woman)", "Gosia (Polish woman)"),
    ("Pim (Dutch)", "Pim (Dutch)"),
    ("Nathalie (Flemish woman)", "Nathalie (Flemish woman)"),
    ("NST (Swedish)", "NST (Swedish)"),
    ("Chaowen (Chinese)", "Chaowen (Chinese)"),
];
/// A natural voice by the name people see.
pub fn natural(label: &str) -> Option<&'static NaturalVoice> {
    NATURAL.iter().find(|v| v.label.eq_ignore_ascii_case(label.trim()))
}
const MAX_QUEUE: usize = 20;
const MAX_PER_USER: usize = 5;
pub static SETTINGS: &[Def] = &[
    Def { key: "ttsProvider", label: "Speech engine. Natural voices sound like a real person and run on the bot's computer; auto uses them, with Windows or Google voices as a backup", kind: Kind::Select(&["auto", "natural", "windows", "google"]), default: Fallback::Str("auto") },
    Def { key: "naturalVoice", label: "Voice for members who haven't picked their own", kind: Kind::Select(VOICE_LABELS), default: Fallback::Str(DEFAULT_VOICE) },
    Def { key: "ttsVoice", label: "Windows voice name, used only by the Windows engine (see /tts diagnose)", kind: Kind::Text { max_len: 100 }, default: Fallback::Str("") },
    Def { key: "ttsLanguage", label: "Language for the Google engine", kind: Kind::Select(LANGS), default: Fallback::Str("en") },
    Def { key: "ttsRate", label: "Speaking speed, from -10 (slow) to 10 (fast). Members can pick their own", kind: Kind::Number { min: -10, max: 10 }, default: Fallback::Int(0) },
    Def { key: "ttsVolume", label: "Volume (%)", kind: Kind::Number { min: 10, max: 100 }, default: Fallback::Int(100) },
    Def { key: "ttsSlow", label: "Speak slowly (Google engine only)", kind: Kind::Toggle, default: Fallback::Bool(false) },
    Def { key: "ttsEcho", label: "Show what is being spoken in chat", kind: Kind::Toggle, default: Fallback::Bool(true) },
    Def { key: "readVoiceChat", label: "Read aloud what people type in the chat of the voice channel I'm in", kind: Kind::Toggle, default: Fallback::Bool(true) },
    Def { key: "announceJoins", label: "Say when someone joins or leaves the voice channel I'm in", kind: Kind::Toggle, default: Fallback::Bool(false) },
    Def { key: "pronounce", label: "How to say words, one per line as word = how to say it (for example: gg = good game)", kind: Kind::List, default: Fallback::None },
    Def { key: "blockedWords", label: "Words I never say out loud (they are skipped)", kind: Kind::List, default: Fallback::None },
    Def { key: "noMicChannel", label: "No-mic channel: messages typed here are read aloud (empty = off)", kind: Kind::Channel, default: Fallback::None },
    Def { key: "noMicAnnounceName", label: "No-mic: say who wrote each message (\"Alex says ...\")", kind: Kind::Toggle, default: Fallback::Bool(true) },
    Def { key: "noMicRequireVoice", label: "No-mic: only read members who are in the bot's voice channel", kind: Kind::Toggle, default: Fallback::Bool(true) },
    Def { key: "noMicSkipPrefixes", label: "No-mic: do not read messages that start like a bot command (separate with spaces)", kind: Kind::Text { max_len: 60 }, default: Fallback::Str("! / . ? $ ; ~ -") },
    Def { key: "maxChars", label: "Max characters per message", kind: Kind::Number { min: 20, max: 1000 }, default: Fallback::Int(300) },
    Def { key: "userCooldownSeconds", label: "Seconds between a member's TTS messages", kind: Kind::Number { min: 0, max: 600 }, default: Fallback::Int(3) },
    Def { key: "autoLeaveMinutes", label: "Leave after N idle minutes", kind: Kind::Number { min: 1, max: 60 }, default: Fallback::Int(5) },
];
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "tts",
    about: "Text-to-speech in your voice channel",
    module: MODULE,
    options: &[],
    subs: &[
        Sub {
            name: "say",
            about: "Speak a message",
            options: &[Opt { name: "text", about: "What to say", takes: Takes::Text, required: true }],
        },
        Sub { name: "join", about: "Make me join your voice channel", options: &[] },
        Sub { name: "leave", about: "Make me leave", options: &[] },
        Sub { name: "skip", about: "Skip the current message", options: &[] },
        Sub { name: "stop", about: "Stop and clear the queue", options: &[] },
        Sub { name: "queue", about: "Show what is waiting", options: &[] },
        Sub { name: "voices", about: "Every voice you can pick, and which one you use", options: &[] },
        Sub {
            name: "voice",
            about: "Pick your own voice or language",
            options: &[
                Opt {
                    name: "voice",
                    about: "A natural voice (hear them all with /tts voices)",
                    takes: Takes::Choice(VOICE_CHOICES),
                    required: false,
                },
                Opt {
                    name: "speed",
                    about: "How fast you talk, from -10 (slow) to 10 (fast)",
                    takes: Takes::Whole { min: -10, max: 10 },
                    required: false,
                },
                Opt {
                    name: "language",
                    about: "Language for the Google engine",
                    takes: Takes::Choice(LANG_CHOICES),
                    required: false,
                },
                Opt {
                    name: "name",
                    about: "A Windows voice name (only for the Windows engine)",
                    takes: Takes::Text,
                    required: false,
                },
            ],
        },
        Sub {
            name: "nickname",
            about: "How your name is said out loud (staff can set it for someone else)",
            options: &[
                Opt {
                    name: "name",
                    about: "How to say your name (leave empty to use your server name again)",
                    takes: Takes::Text,
                    required: false,
                },
                Opt {
                    name: "member",
                    about: "(Staff) Set it for this member instead",
                    takes: Takes::Member,
                    required: false,
                },
            ],
        },
        Sub {
            name: "pronounce",
            about: "(Staff) Teach me how to say a word",
            options: &[
                Opt {
                    name: "word",
                    about: "The word as people type it, for example gg",
                    takes: Takes::Text,
                    required: true,
                },
                Opt {
                    name: "say",
                    about: "How to say it, for example good game (leave empty to forget the word)",
                    takes: Takes::Text,
                    required: false,
                },
            ],
        },
        Sub {
            name: "mute",
            about: "(Staff) Stop or allow a member's messages being read aloud",
            options: &[
                Opt { name: "member", about: "Who", takes: Takes::Member, required: true },
                Opt {
                    name: "muted",
                    about: "Yes to stop reading them, no to allow it again",
                    takes: Takes::YesNo,
                    required: true,
                },
            ],
        },
        Sub {
            name: "setup",
            about: "(Staff) Choose the no-mic channel whose messages are read aloud",
            options: &[Opt { name: "channel", about: "Text channel", takes: Takes::Channel, required: true }],
        },
        Sub {
            name: "reading",
            about: "Choose whether your messages in the no-mic channel are read aloud",
            options: &[Opt { name: "enabled", about: "On or off", takes: Takes::YesNo, required: true }],
        },
        Sub { name: "diagnose", about: "Test every step of text-to-speech and show what is wrong", options: &[] },
    ],
}];

/// Text that is safe and pleasant to speak: no links, mentions, markdown or custom-emoji ids (Good Boy 3's cleanForSpeech).
pub fn clean_for_speech(s: &str) -> String {
    static R: OnceLock<[Regex; 3]> = OnceLock::new();
    let r = R.get_or_init(|| {
        [
            Regex::new(r"(?i)https?://\S+").unwrap(),
            Regex::new(r"<a?:(\w+):\d+>").unwrap(),
            Regex::new(r"<[@#&!]+\d+>").unwrap(),
        ]
    });
    let t = r[0].replace_all(s, " link ");
    let t = r[1].replace_all(&t, " $1 ");
    let t = r[2].replace_all(&t, " ");
    let t: String = t.chars().filter(|c| !"*_~`|>".contains(*c)).collect();
    let t = calm(&t);
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Spam made speakable: a letter or mark held down ("noooooo", "!!!!!!") is said twice at most, and a long run of
/// digits is "a long number" instead of a minute of numbers.
pub fn calm(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let (mut last, mut run) = (None, 0);
    for c in s.chars() {
        if Some(c) == last {
            run += 1;
        } else {
            last = Some(c);
            run = 1;
        }
        if run <= 2 || c.is_ascii_digit() {
            out.push(c);
        }
    }
    static LONG: OnceLock<Regex> = OnceLock::new();
    LONG.get_or_init(|| Regex::new(r"\d{9,}").unwrap()).replace_all(&out, " a long number ").into_owned()
}
/// The server's pronunciation list applied: whole words only, any case ("GG" and "gg" both become "good game").
pub fn pronounce(text: &str, lines: &[String]) -> String {
    let mut out = text.to_string();
    for line in lines {
        let Some((word, say)) = line.split_once('=') else { continue };
        let (word, say) = (word.trim(), say.trim());
        if word.is_empty() {
            continue;
        }
        if let Ok(r) = Regex::new(&format!(r"(?i)(^|[^\w]){}($|[^\w])", regex::escape(word))) {
            out = r.replace_all(&out, |c: &regex::Captures| format!("{}{say}{}", &c[1], &c[2])).into_owned();
        }
    }
    out
}
/// Words that are never said: each one is taken out, whole words only.
pub fn skip_words(text: &str, words: &[String]) -> String {
    let mut out = text.to_string();
    for w in words.iter().map(|w| w.trim()).filter(|w| !w.is_empty()) {
        if let Ok(r) = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(w))) {
            out = r.replace_all(&out, " ").into_owned();
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Looks like a command for another bot ("!play x", "/help")? A prefix followed by a letter or digit; "..." and "!!" are words.
pub fn looks_like_command(text: &str, prefixes: &[&str]) -> bool {
    let t = text.trim();
    prefixes.iter().any(|p| t.starts_with(p) && t[p.len()..].chars().next().is_some_and(char::is_alphanumeric))
}

/// One message waiting to be spoken.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: u64,
    pub text: String,
    pub by: String,
    pub lang: String,
    pub voice: Option<String>,
    /// The natural voice (its label) and the speed, -10 to 10.
    pub natural: String,
    pub rate: i64,
    /// Where it was asked (a problem is shown there) and, for a no-mic message, the message to put a ⚠️ on.
    pub channel: String,
    pub message: Option<String>,
}
#[derive(Default)]
struct State {
    channel: String,
    queue: VecDeque<Item>,
    current: Option<Item>,
    idle_since: i64,
    alone_since: Option<i64>,
    /// Who is in the voice channel with the bot, so joins and leaves can be said out loud.
    present: Vec<String>,
}
#[derive(Default)]
struct Memory {
    states: HashMap<String, State>,
    last_say: HashMap<String, i64>,
    next_id: u64,
}
fn memory() -> std::sync::MutexGuard<'static, Memory> {
    static M: OnceLock<Mutex<Memory>> = OnceLock::new();
    M.get_or_init(Mutex::default).lock().unwrap_or_else(|p| p.into_inner())
}

/// What the Discord layer does for text-to-speech.
#[derive(Debug, Clone, PartialEq)]
pub enum TtsCmd {
    /// Join this voice channel.
    Join {
        voice: String,
    },
    /// Say one message (the voice joins first if it must). The layer tells `Heard::TtsEnded` or `TtsFailed` after.
    Speak {
        id: u64,
        voice: String,
        text: String,
        lang: String,
        voice_name: Option<String>,
        natural: String,
        provider: String,
        rate: i64,
        volume: u8,
        slow: bool,
    },
    /// Stop what is being said.
    Stop,
    Leave,
}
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

pub struct Tts<'a> {
    pub db: &'a Db,
    pub settings: &'a Settings,
    pub dir: &'a Directory,
    pub guild: &'a str,
}
impl Tts<'_> {
    fn int(&self, k: &str) -> i64 {
        self.settings.int(self.guild, MODULE, k)
    }
    fn text(&self, k: &str) -> Option<String> {
        self.settings.text(self.guild, MODULE, k).filter(|v| !v.is_empty())
    }
    fn prefs(&self, user: &str) -> serde_json::Value {
        Data { db: self.db, guild: self.guild, module: MODULE }.get(&format!("pref:{user}")).unwrap_or(json!({}))
    }
    fn set_prefs(&self, user: &str, v: &serde_json::Value) {
        Data { db: self.db, guild: self.guild, module: MODULE }.set(&format!("pref:{user}"), v);
    }
    /// The next waiting message goes to the Discord layer.
    fn next(&self, now: i64) -> Vec<Action> {
        let mut m = memory();
        let Some(st) = m.states.get_mut(self.guild) else { return Vec::new() };
        if st.current.is_some() {
            return Vec::new();
        }
        let Some(item) = st.queue.pop_front() else {
            st.idle_since = now;
            return Vec::new();
        };
        let cmd = TtsCmd::Speak {
            id: item.id,
            voice: st.channel.clone(),
            text: item.text.clone(),
            lang: item.lang.clone(),
            voice_name: item.voice.clone(),
            natural: item.natural.clone(),
            provider: self.text("ttsProvider").unwrap_or_else(|| "auto".into()),
            rate: item.rate,
            volume: self.int("ttsVolume").clamp(10, 100) as u8,
            slow: self.settings.bool(self.guild, MODULE, "ttsSlow"),
        };
        st.current = Some(item);
        vec![Action::Tts(cmd)]
    }
    /// Puts a message in the queue after the checks. `Err` is what to tell the member.
    fn queue(
        &self,
        text: &str,
        by: &str,
        channel: &str,
        message: Option<&str>,
        in_voice: Option<String>,
        now: i64,
    ) -> Result<(usize, Vec<Action>), String> {
        let pref = self.prefs(by);
        if pref["muted"] == true {
            return Err("A staff member turned off text-to-speech for you.".into());
        }
        let natural = pref["natural"]
            .as_str()
            .and_then(natural)
            .or_else(|| self.text("naturalVoice").as_deref().and_then(natural))
            .map(|v| v.label)
            .unwrap_or(DEFAULT_VOICE)
            .to_string();
        let lang = pref["lang"]
            .as_str()
            .map(str::to_string)
            .or_else(|| self.text("ttsLanguage"))
            .unwrap_or_else(|| "en".into());
        let voice = pref["voice"].as_str().map(str::to_string).or_else(|| self.text("ttsVoice"));
        let rate = pref["rate"].as_i64().unwrap_or_else(|| self.int("ttsRate")).clamp(-10, 10);
        let text = self.spoken(text);
        if !text.chars().any(char::is_alphanumeric) {
            return Err("There is nothing speakable in that.".into());
        }
        let text = text.as_str();
        {
            let mut m = memory();
            let wait = self.int("userCooldownSeconds") * 1000;
            let key = format!("{}:{by}", self.guild);
            if now - m.last_say.get(&key).copied().unwrap_or(0) < wait {
                return Err("One moment between TTS messages.".into());
            }
            let guild = self.guild.to_string();
            match m.states.get(&guild) {
                Some(st) => {
                    if in_voice.as_deref() != Some(st.channel.as_str()) {
                        return Err(format!("Join <#{}> to use TTS with me.", st.channel));
                    }
                    if st.queue.len() >= MAX_QUEUE {
                        return Err("The TTS queue is full - try again in a moment.".into());
                    }
                    if st.queue.iter().filter(|q| q.by == by).count() >= MAX_PER_USER {
                        return Err(format!("You can have {MAX_PER_USER} messages waiting at once."));
                    }
                }
                None => {
                    let Some(vc) = in_voice else { return Err("Join a voice channel first.".into()) };
                    let present = self.dir.in_voice(self.guild, &vc);
                    m.states
                        .insert(guild.clone(), State { channel: vc, idle_since: now, present, ..Default::default() });
                }
            }
            m.last_say.insert(key, now);
            if m.last_say.len() > 5000 {
                m.last_say.retain(|_, t| now - *t < 60_000);
            }
            m.next_id += 1;
            let id = m.next_id;
            let st = m.states.get_mut(&guild).unwrap();
            st.queue.push_back(Item {
                id,
                text: text.to_string(),
                by: by.into(),
                lang,
                voice,
                natural,
                rate,
                channel: channel.into(),
                message: message.map(str::to_string),
            });
        }
        let waiting = {
            let m = memory();
            m.states.get(self.guild).map(|s| s.queue.len() + usize::from(s.current.is_some())).unwrap_or(0)
        };
        Ok((waiting, self.next(now)))
    }
    /// A message in the no-mic channel (Good Boy 3's noMicPlan): read aloud while the bot is in voice.
    pub fn on_message(&self, ev: &MessageEvent) -> Vec<Action> {
        if ev.author.bot {
            return Vec::new();
        }
        let channel = {
            let m = memory();
            match m.states.get(self.guild) {
                Some(s) => s.channel.clone(),
                None => return Vec::new(),
            }
        };
        // the no-mic channel, or the chat built into the voice channel the bot is in (it has the voice channel's id)
        let voice_chat = ev.place.channel == channel && self.settings.bool(self.guild, MODULE, "readVoiceChat");
        if self.text("noMicChannel").as_deref() != Some(ev.place.channel.as_str()) && !voice_chat {
            return Vec::new();
        }
        if self.prefs(&ev.author.id)["noMic"].as_bool() == Some(false) {
            return Vec::new();
        }
        let in_voice = self.dir.voice_of(self.guild, &ev.author.id);
        if self.settings.bool(self.guild, MODULE, "noMicRequireVoice") && in_voice.as_deref() != Some(channel.as_str())
        {
            return Vec::new();
        }
        let prefixes = self.text("noMicSkipPrefixes").unwrap_or_default();
        let prefixes: Vec<&str> = prefixes.split_whitespace().collect();
        if looks_like_command(&ev.text, &prefixes) {
            return Vec::new();
        }
        let text: String =
            clean_for_speech(&ev.text.replace('@', "")).chars().take(self.int("maxChars") as usize).collect();
        if !text.chars().any(char::is_alphanumeric) {
            return Vec::new();
        }
        let who: String =
            clean_for_speech(&self.spoken_name(&ev.author.id, &ev.author.name)).chars().take(40).collect();
        // in a busy call, the same person talking again doesn't need their name said each time
        let same = {
            let m = memory();
            m.states
                .get(self.guild)
                .and_then(|s| s.queue.back().or(s.current.as_ref()))
                .is_some_and(|i| i.by == ev.author.id && i.message.is_some())
        };
        let spoken = if self.settings.bool(self.guild, MODULE, "noMicAnnounceName") && !who.is_empty() && !same {
            format!("{who} says {text}")
        } else {
            text
        };
        self.queue(&spoken, &ev.author.id, &ev.place.channel, Some(&ev.id), in_voice, ev.at_ms)
            .map(|r| r.1)
            .unwrap_or_default()
    }
    /// The words as they will be said: the server's pronunciations, without its skipped words.
    fn spoken(&self, text: &str) -> String {
        let said = pronounce(text, &self.settings.list(self.guild, MODULE, "pronounce"));
        skip_words(&said, &self.settings.list(self.guild, MODULE, "blockedWords"))
    }
    /// How a member's name is said: their spoken nickname, or else their server name.
    fn spoken_name(&self, user: &str, name: &str) -> String {
        self.prefs(user)["nick"]
            .as_str()
            .filter(|n| !n.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| name.to_string())
    }
    /// Someone moved between voice channels: when joins are said out loud, the bot says who came and went.
    pub fn on_voice(
        &self,
        member: &crate::Member,
        before: Option<&str>,
        now_in: Option<&str>,
        now: i64,
    ) -> Vec<Action> {
        if member.bot || before == now_in || Some(member.id.as_str()) == self.dir.me().as_deref() {
            return Vec::new();
        }
        let channel = {
            let m = memory();
            match m.states.get(self.guild) {
                Some(s) => s.channel.clone(),
                None => return Vec::new(),
            }
        };
        let came = now_in == Some(channel.as_str());
        let went = before == Some(channel.as_str());
        if !came && !went {
            return Vec::new();
        }
        {
            let mut m = memory();
            if let Some(st) = m.states.get_mut(self.guild) {
                if came && !st.present.contains(&member.id) {
                    st.present.push(member.id.clone());
                }
                if went {
                    st.present.retain(|u| *u != member.id);
                }
            }
        }
        if !self.settings.bool(self.guild, MODULE, "announceJoins") {
            return Vec::new();
        }
        let who: String = clean_for_speech(&self.spoken_name(&member.id, &member.name)).chars().take(40).collect();
        if who.is_empty() {
            return Vec::new();
        }
        let line = if came { format!("{who} joined") } else { format!("{who} left") };
        let (natural, rate) = (
            self.text("naturalVoice")
                .as_deref()
                .and_then(natural)
                .map(|v| v.label)
                .unwrap_or(DEFAULT_VOICE)
                .to_string(),
            self.int("ttsRate"),
        );
        {
            let mut m = memory();
            m.next_id += 1;
            let id = m.next_id;
            let Some(st) = m.states.get_mut(self.guild) else { return Vec::new() };
            if st.queue.len() >= MAX_QUEUE {
                return Vec::new();
            }
            let lang = self.text("ttsLanguage").unwrap_or_else(|| "en".into());
            st.queue.push_back(Item {
                id,
                text: line,
                by: member.id.clone(),
                lang,
                voice: self.text("ttsVoice"),
                natural,
                rate,
                channel: channel.clone(),
                message: None,
            });
        }
        self.next(now)
    }
    /// The Discord layer finished a message, or could not say it.
    pub fn heard(&self, id: u64, failed: Option<&str>, now: i64) -> Vec<Action> {
        let item = {
            let mut m = memory();
            let Some(st) = m.states.get_mut(self.guild) else { return Vec::new() };
            if st.current.as_ref().map(|c| c.id) != Some(id) {
                return Vec::new();
            }
            st.idle_since = now;
            st.current.take()
        };
        let mut out = Vec::new();
        if let (Some(why), Some(item)) = (failed, item) {
            match &item.message {
                Some(m) => {
                    out.push(Action::React {
                        channel: item.channel.clone(), message: m.clone(), emoji: "⚠️".into()
                    })
                }
                None => out.push(Action::Send {
                    channel: item.channel.clone(),
                    card: Card::new(Area::General).line(format!(
                        "⚠️ <@{}> I couldn't speak that: {}. An admin can run `/tts diagnose`.",
                        item.by,
                        short(why, 280)
                    )),
                    ping: Vec::new(),
                    roles: Vec::new(),
                }),
            }
        }
        out.extend(self.next(now));
        out
    }
    /// Leaving voice when idle for a while, or alone in the channel for 30 seconds.
    pub fn tick(&self, now: i64) -> Vec<Action> {
        let humans = {
            let m = memory();
            m.states.get(self.guild).map(|s| s.channel.clone())
        }
        .map(|c| {
            self.dir
                .in_voice(self.guild, &c)
                .into_iter()
                .filter(|u| Some(u.as_str()) != self.dir.me().as_deref())
                .count()
        });
        let mut m = memory();
        let Some(st) = m.states.get_mut(self.guild) else { return Vec::new() };
        let alone = humans == Some(0);
        if alone {
            st.alone_since.get_or_insert(now);
        } else {
            st.alone_since = None;
        }
        let left_alone = st.alone_since.is_some_and(|t| now - t >= 30_000);
        let idle =
            st.current.is_none() && st.queue.is_empty() && now - st.idle_since >= self.int("autoLeaveMinutes") * 60_000;
        if left_alone || idle {
            m.states.remove(self.guild);
            return vec![Action::Tts(TtsCmd::Leave)];
        }
        Vec::new()
    }
    /// The bot is no longer in voice (disconnected): the queue is forgotten.
    pub fn left(&self) {
        memory().states.remove(self.guild);
    }
    /// Is anything being said, or waiting to be said, in any server?
    pub fn speaking() -> bool {
        memory().states.values().any(|s| s.current.is_some() || !s.queue.is_empty())
    }
    pub fn guilds() -> Vec<String> {
        memory().states.keys().cloned().collect()
    }

    pub fn command(&self, ev: &CommandEvent) -> Vec<Action> {
        if !perms::allowed(self.db, self.guild, &ev.member, USE) {
            return private(format!("You don't have permission for that (`{}`).", USE.key));
        }
        let me = ev.member.id.as_str();
        let arg = |k: &str| ev.args.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let control = perms::allowed(self.db, self.guild, &ev.member, CONTROL);
        let need_control = || private(format!("You need the `{}` permission for that.", CONTROL.key));
        let in_voice = self.dir.voice_of(self.guild, me);
        let current_state = |f: &dyn Fn(&State) -> String| {
            let m = memory();
            m.states.get(self.guild).map(f)
        };
        match ev.sub.as_deref().unwrap_or("say") {
            "say" => {
                let text: String = clean_for_speech(&arg("text").unwrap_or_default())
                    .chars()
                    .take(self.int("maxChars") as usize)
                    .collect();
                if text.is_empty() {
                    return private("There is nothing speakable in that.");
                }
                match self.queue(&text, me, &ev.place.channel, None, in_voice, ev.at_ms) {
                    Err(no) => private(no),
                    Ok((waiting, mut cmds)) => {
                        let echo = self.settings.bool(self.guild, MODULE, "ttsEcho");
                        let mut card = Card::new(Area::General)
                            .line(format!("🔊 <@{me}> queued ({waiting} in line): {}", short(&text, 150)));
                        card.private = !echo;
                        let mut out = vec![Action::Reply { card }];
                        out.append(&mut cmds);
                        out
                    }
                }
            }
            "join" => {
                let Some(vc) = in_voice else { return private("Join a voice channel first.") };
                {
                    let mut m = memory();
                    if let Some(st) = m.states.get(self.guild) {
                        if st.channel != vc {
                            return private(format!("Join <#{}> to use TTS with me.", st.channel));
                        }
                    } else {
                        let present = self.dir.in_voice(self.guild, &vc);
                        m.states.insert(
                            self.guild.to_string(),
                            State { channel: vc.clone(), idle_since: ev.at_ms, present, ..Default::default() },
                        );
                    }
                }
                let chat = self.settings.bool(self.guild, MODULE, "readVoiceChat");
                let reading = match (self.text("noMicChannel"), chat) {
                    (Some(c), true) => format!("Anything typed in <#{c}> or in this voice channel's chat is read aloud, with no command needed."),
                    (Some(c), false) => format!("Anything typed in <#{c}> is read aloud, with no command needed."),
                    (None, true) => "Anything typed in this voice channel's chat is read aloud, with no command needed. `/tts say` works too.".into(),
                    (None, false) => "Use `/tts say`, or set a no-mic channel with `/tts setup`.".into(),
                };
                let reading = format!(
                    "{reading}{}",
                    if self.dir.reads_messages() || self.text("noMicChannel").is_none() && !chat {
                        ""
                    } else {
                        " ⚠️ But I can't read message text until **Message Content Intent** is on in the Developer Portal."
                    }
                );
                let mut out = private(format!("Joined <#{vc}>. {reading}"));
                out.push(Action::Tts(TtsCmd::Join { voice: vc }));
                out
            }
            "queue" => {
                let rows = {
                    let m = memory();
                    m.states
                        .get(self.guild)
                        .map(|s| {
                            s.current
                                .iter()
                                .map(|c| format!("▶️ <@{}>: {}", c.by, short(&c.text, 60)))
                                .chain(
                                    s.queue
                                        .iter()
                                        .enumerate()
                                        .map(|(n, q)| format!("{}. <@{}>: {}", n + 1, q.by, short(&q.text, 60))),
                                )
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default()
                };
                if rows.is_empty() {
                    return private("The queue is empty.");
                }
                let mut card = Card::new(Area::General).title("TTS queue").line(rows.join("\n")).private();
                card.accent = Some(0x5865f2);
                vec![Action::Reply { card }]
            }
            "skip" | "stop" | "leave" => {
                let sub = ev.sub.as_deref().unwrap_or("");
                if current_state(&|s| s.channel.clone()).is_none() {
                    return private("I'm not in a voice channel.");
                }
                if sub == "skip" {
                    let mine = {
                        let m = memory();
                        m.states.get(self.guild).and_then(|s| s.current.as_ref().map(|c| c.by == me)).unwrap_or(false)
                    };
                    if !control && !mine {
                        return private("Only the person who queued it (or a moderator) can skip.");
                    }
                    let mut out = private("⏭️ Skipped.");
                    out.push(Action::Tts(TtsCmd::Stop));
                    return out;
                }
                if !control {
                    return need_control();
                }
                if sub == "stop" {
                    if let Some(st) = memory().states.get_mut(self.guild) {
                        st.queue.clear();
                    }
                    let mut out = private("⏹️ Cleared the queue.");
                    out.push(Action::Tts(TtsCmd::Stop));
                    return out;
                }
                memory().states.remove(self.guild);
                let mut out = private("👋 Left the voice channel.");
                out.push(Action::Tts(TtsCmd::Leave));
                out
            }
            "voices" => {
                let mine = self.prefs(me)["natural"]
                    .as_str()
                    .and_then(natural)
                    .or_else(|| self.text("naturalVoice").as_deref().and_then(natural))
                    .map(|v| v.label)
                    .unwrap_or(DEFAULT_VOICE);
                let rows: Vec<String> = NATURAL
                    .iter()
                    .map(|v| if v.label == mine { format!("**{}** ← yours", v.label) } else { v.label.to_string() })
                    .collect();
                let credits: Vec<&str> = NATURAL.iter().filter_map(|v| v.credit).collect();
                let mut card = Card::new(Area::General).title("🗣️ Voices").line(rows.join("\n")).line("Pick yours with `/voice tts voice`. Each voice is fetched once, the first time someone uses it, so its first message may come in a backup voice.").line(format!("-# {}", credits.join(" · "))).private();
                card.accent = Some(0x5865f2);
                vec![Action::Reply { card }]
            }
            "diagnose" => {
                if !control {
                    return need_control();
                }
                vec![Action::TtsInfo {
                    diagnose: true,
                    provider: self.text("ttsProvider").unwrap_or_else(|| "auto".into()),
                    voice: self.text("ttsVoice"),
                    lang: self.text("ttsLanguage").unwrap_or_else(|| "en".into()),
                    natural: self.text("naturalVoice").unwrap_or_else(|| DEFAULT_VOICE.into()),
                }]
            }
            "voice" => {
                let (pick, speed, lang, name) = (arg("voice"), arg("speed"), arg("language"), arg("name"));
                if pick.is_none() && speed.is_none() && lang.is_none() && name.is_none() {
                    return private("Pick a voice, a speed, a language or a Windows voice name.");
                }
                let mut pref = self.prefs(me);
                let mut said = Vec::new();
                if let Some(p) = &pick {
                    let Some(v) = natural(p) else {
                        return private("I don't know that voice. See `/voice tts voices`.");
                    };
                    pref["natural"] = json!(v.label);
                    said.push(format!("voice **{}**", v.label));
                }
                if let Some(n) = speed.as_deref().and_then(|s| s.parse::<i64>().ok()) {
                    pref["rate"] = json!(n.clamp(-10, 10));
                    said.push(format!("speed **{}**", n.clamp(-10, 10)));
                }
                if let Some(l) = &lang {
                    pref["lang"] = json!(l);
                    said.push(format!("Google language **{l}**"));
                }
                if let Some(n) = &name {
                    pref["voice"] = json!(short(n, 100));
                    said.push(format!("Windows voice **{}**", short(n, 100)));
                }
                self.set_prefs(me, &pref);
                private(format!("Saved: {}.", said.join(", ")))
            }
            "nickname" => {
                let target = arg("member")
                    .map(|m| m.trim_start_matches("<@").trim_start_matches('!').trim_end_matches('>').to_string());
                let who = match &target {
                    Some(t) if t != me => {
                        if !control {
                            return need_control();
                        }
                        t.clone()
                    }
                    _ => me.to_string(),
                };
                let mut pref = self.prefs(&who);
                let nick = arg("name")
                    .map(|n| clean_for_speech(&n).chars().take(40).collect::<String>())
                    .filter(|n| !n.is_empty());
                match &nick {
                    Some(n) => pref["nick"] = json!(n),
                    None => {
                        if let Some(o) = pref.as_object_mut() {
                            o.remove("nick");
                        }
                    }
                }
                self.set_prefs(&who, &pref);
                let whose = if who == me { "Your name".to_string() } else { format!("<@{who}>'s name") };
                private(match nick {
                    Some(n) => format!("{whose} will be said as **{n}**."),
                    None => format!("{whose} will be said as it shows in the server again."),
                })
            }
            "pronounce" => {
                if !control {
                    return need_control();
                }
                let Some(word) = arg("word").map(|w| short(&w, 40)) else { return private("Type the word.") };
                let mut lines: Vec<String> = self
                    .settings
                    .list(self.guild, MODULE, "pronounce")
                    .into_iter()
                    .filter(|l| l.split_once('=').map(|(w, _)| !w.trim().eq_ignore_ascii_case(&word)).unwrap_or(true))
                    .collect();
                let say = arg("say").map(|s| short(&s, 100));
                if let Some(s) = &say {
                    if lines.len() >= 200 {
                        return private("The list is full (200 words). Remove some on the dashboard first.");
                    }
                    lines.push(format!("{word} = {s}"));
                }
                let _ = self.settings.set(self.guild, MODULE, "pronounce", &json!(lines));
                private(match say {
                    Some(s) => format!("Got it: **{word}** is said as **{s}**."),
                    None => format!("Forgot how to say **{word}**."),
                })
            }
            "mute" => {
                if !control {
                    return need_control();
                }
                let Some(who) = arg("member")
                    .map(|m| m.trim_start_matches("<@").trim_start_matches('!').trim_end_matches('>').to_string())
                else {
                    return private("Pick a member.");
                };
                let on = matches!(arg("muted").as_deref(), Some("true" | "yes" | "on"));
                let mut pref = self.prefs(&who);
                pref["muted"] = json!(on);
                self.set_prefs(&who, &pref);
                private(if on {
                    format!("I won't read <@{who}>'s messages aloud.")
                } else {
                    format!("<@{who}>'s messages can be read aloud again.")
                })
            }
            "reading" => {
                let on = matches!(arg("enabled").as_deref(), Some("true" | "yes" | "on"));
                let mut pref = self.prefs(me);
                pref["noMic"] = json!(on);
                self.set_prefs(me, &pref);
                private(if on {
                    "Your messages in the no-mic channel will be read aloud."
                } else {
                    "Your messages will no longer be read aloud."
                })
            }
            "setup" => {
                if !control {
                    return need_control();
                }
                let Some(ch) = arg("channel") else { return private("Pick a text channel.") };
                let _ = self.settings.set(self.guild, MODULE, "noMicChannel", &json!(ch));
                let note = if self.dir.reads_messages() {
                    ""
                } else {
                    "\n⚠️ I can't read message text yet: turn on **Message Content Intent** in the Developer Portal (Bot > Privileged Gateway Intents) and restart me."
                };
                private(format!("Messages typed in <#{ch}> will be read aloud while I'm in a voice channel. Use `/tts join` from a voice channel to start.{note}"))
            }
            _ => private("Unknown option."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spam_is_calmed_and_long_numbers_are_not_read_out() {
        assert_eq!(calm("noooooooo!!!!!!"), "noo!!");
        assert!(calm("call 1234567890123 now").contains("a long number"));
        assert_eq!(calm("100 or 2026"), "100 or 2026");
        assert_eq!(clean_for_speech("**hiiiiii** <@123> https://x.y/z"), "hii link");
    }
    #[test]
    fn the_pronunciation_list_swaps_whole_words_in_any_case() {
        let list = vec!["gg = good game".to_string(), "bgl=Basic Ghost Labs".to_string(), "broken line".to_string()];
        assert_eq!(pronounce("GG everyone, gg!", &list), "good game everyone, good game!");
        assert_eq!(pronounce("eggs", &list), "eggs");
        assert_eq!(pronounce("bgl rocks", &list), "Basic Ghost Labs rocks");
        assert_eq!(skip_words("you are a Dummy ok", &["dummy".into()]), "you are a ok");
    }
    #[test]
    fn every_natural_voice_can_be_picked_in_discord_and_on_the_dashboard() {
        assert_eq!(VOICE_LABELS.len(), NATURAL.len());
        assert!(VOICE_CHOICES.len() <= 25, "Discord shows at most 25 choices");
        for (k, v) in NATURAL.iter().enumerate() {
            assert_eq!(VOICE_LABELS[k], v.label);
            assert_eq!(VOICE_CHOICES[k], (v.label, v.label));
            assert!(v.label.len() <= 100);
        }
        assert_eq!(natural("cori (british woman)").map(|v| v.lang), Some("en"));
    }
}
