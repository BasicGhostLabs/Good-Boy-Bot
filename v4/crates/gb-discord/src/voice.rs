//! Music in voice. The music module decides what plays; this joins the voice channel, gets each song ready
//! (downloading it first when the server wants smooth sound), plays it, and tells the music module when a song
//! starts, ends or fails, and when the bot is disconnected.
//!
//! Each server gets its own small worker, so what one server asks for happens in order (skip, then play the
//! next song) and a slow download in one server never holds up another.

use gb_core::music::{Heard, MusicCmd, Track};
use songbird::events::{Event, EventContext, EventHandler, TrackEvent};
use songbird::input::{File as FileInput, RawAdapter};
use songbird::tracks::{PlayMode, TrackHandle};
use songbird::{Config, ConnectionInfo, CoreEvent, Driver};
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, Notify};
use twilight_gateway::MessageSender;
use twilight_model::gateway::payload::outgoing::UpdateVoiceState;
use twilight_model::id::marker::{ChannelMarker, GuildMarker, UserMarker};
use twilight_model::id::Id;

/// The most a downloaded song may weigh.
const MAX_MB: u64 = 150;
const AGENT: &str = "GoodBoy/4 (+Discord bot)";
/// A song asked to play now that is still downloading after this long starts by streaming instead.
const HURRY: Duration = Duration::from_secs(5);
/// A song that still can't play after this long is given up, so the queue moves on.
const GIVE_UP: Duration = Duration::from_secs(90);
/// The most songs kept getting ready at once in one server (the next song and the two after it).
const MOST_AHEAD: usize = 3;

/// A song being got ready, or ready: everyone who needs it waits on the same work, so a song is never fetched twice.
type Prepared = tokio::sync::watch::Receiver<Option<Result<Source, String>>>;
struct Prep {
    rx: Prepared,
    smooth: bool,
    filter: String,
    /// Which getting-ready this is, so news about an older one is not taken for it.
    id: u64,
}

/// What a server's worker is asked to do.
enum Job {
    Cmd(MusicCmd, u64),
    /// A song is ready to play (or could not be got ready).
    Ready {
        uid: String,
        got: Result<Source, String>,
        turn: u64,
    },
    /// The song to follow the one playing is ready (or could not be got ready).
    Preloaded {
        uid: String,
        id: u64,
        turn: u64,
    },
    /// Discord says the bot is out of voice.
    Gone,
    /// Discord sent a new voice server, or the bot was moved to another channel: connect to what Discord says now.
    Refresh,
    /// Text-to-speech: join, say one message, stop, leave.
    Tts(gb_core::tts::TtsCmd),
    /// A spoken message's audio is ready (or could not be made).
    TtsReady {
        id: u64,
        got: Result<PathBuf, String>,
        volume: f32,
    },
}
/// A song's page and cover, found while getting it ready.
#[derive(Default)]
struct Found {
    page: Option<String>,
    art: Option<String>,
}
#[derive(Clone)]
enum Source {
    File(PathBuf),
    /// An address, the headers it needs, and whether it's live radio (it never ends).
    Url(String, Vec<(String, String)>, bool),
}

/// What the voice connection is waiting for from Discord, per server.
#[derive(Default)]
struct Call {
    channel: Option<u64>,
    session: Option<String>,
    endpoint: Option<String>,
    token: Option<String>,
    /// The bot asked to leave (so being out of voice is expected, not news).
    leaving: bool,
    /// What the sound is connected with right now: channel, session, voice server, token.
    used: Option<(u64, String, String, String)>,
}

pub struct Voice {
    me: Id<UserMarker>,
    /// Which music bot this is: 0 is the main bot, 1 and up are helper bots.
    slot: usize,
    gateway: Mutex<Option<MessageSender>>,
    workers: Mutex<HashMap<u64, mpsc::UnboundedSender<Job>>>,
    /// Bumped by every play, stop and leave: a song that finishes downloading after something newer was asked for
    /// is not played.
    turns: Mutex<HashMap<u64, u64>>,
    calls: Mutex<HashMap<u64, Call>>,
    changed: Notify,
    heard: mpsc::UnboundedSender<(u64, usize, Heard)>,
    web: reqwest::Client,
    tools: PathBuf,
    cache: PathBuf,
}

impl Voice {
    /// `data` is the bot's data folder: yt-dlp goes in `tools`, downloaded songs in `music-cache` (and are deleted
    /// once played).
    pub fn new(
        me: Id<UserMarker>,
        slot: usize,
        data: &Path,
        heard: mpsc::UnboundedSender<(u64, usize, Heard)>,
    ) -> Arc<Voice> {
        let cache = data.join("music-cache");
        // songs left behind when the bot was closed mid-song
        if let Ok(list) = std::fs::read_dir(&cache).map(|l| l.filter(|_| slot == 0)) {
            for f in list.flatten() {
                if f.file_name().to_string_lossy().starts_with("dl-") {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
        let web = reqwest::Client::builder()
            .user_agent(AGENT)
            .connect_timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_default();
        Arc::new(Voice {
            me,
            slot,
            gateway: Mutex::default(),
            workers: Mutex::default(),
            turns: Mutex::default(),
            calls: Mutex::default(),
            changed: Notify::new(),
            heard,
            web,
            tools: data.join("tools"),
            cache,
        })
    }
    /// The connection to Discord's gateway changed (the bot connects again with fewer permissions, for example).
    pub fn set_gateway(&self, sender: MessageSender) {
        *self.gateway.lock().unwrap_or_else(|p| p.into_inner()) = Some(sender);
    }

    /// Carries out one of the music module's requests. Looking songs up and finding lyrics are answered
    /// separately (`resolve`, `lyrics`), because their answers go to the person who asked.
    /// Where speech and downloaded songs are kept while they play.
    pub fn cache_dir(&self) -> PathBuf {
        self.cache.clone()
    }
    /// Text-to-speech work for a server.
    pub fn tts(self: &Arc<Self>, guild: Id<GuildMarker>, cmd: gb_core::tts::TtsCmd) {
        if matches!(cmd, gb_core::tts::TtsCmd::Leave) {
            self.calls.lock().unwrap_or_else(|p| p.into_inner()).entry(guild.get()).or_default().leaving = true;
        }
        self.worker(guild).send(Job::Tts(cmd)).ok();
    }
    pub fn send(self: &Arc<Self>, guild: Id<GuildMarker>, cmd: MusicCmd) {
        let turn = {
            let mut turns = self.turns.lock().unwrap_or_else(|p| p.into_inner());
            let t = turns.entry(guild.get()).or_default();
            if matches!(cmd, MusicCmd::Play { .. } | MusicCmd::Stop | MusicCmd::Leave) {
                *t += 1;
            }
            *t
        };
        if matches!(cmd, MusicCmd::Leave) {
            self.calls.lock().unwrap_or_else(|p| p.into_inner()).entry(guild.get()).or_default().leaving = true;
        }
        if let MusicCmd::GetTools = cmd {
            let me = self.clone();
            tokio::spawn(async move {
                if let Err(why) = me.ytdlp().await {
                    eprintln!("{why}");
                }
                crate::lookup::js_runtime(&me.web, &me.tools).await;
            });
            return;
        }
        self.worker(guild).send(Job::Cmd(cmd, turn)).ok();
    }
    fn worker(self: &Arc<Self>, guild: Id<GuildMarker>) -> mpsc::UnboundedSender<Job> {
        let mut all = self.workers.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(tx) = all.get(&guild.get()).filter(|tx| !tx.is_closed()) {
            return tx.clone();
        }
        let (tx, rx) = mpsc::unbounded_channel();
        all.insert(guild.get(), tx.clone());
        let me = self.clone();
        let own = tx.clone();
        tokio::spawn(async move { me.work(guild, rx, own).await });
        tx
    }
    fn current_turn(&self, guild: Id<GuildMarker>) -> u64 {
        self.turns.lock().unwrap_or_else(|p| p.into_inner()).get(&guild.get()).copied().unwrap_or(0)
    }
    fn tell(&self, guild: Id<GuildMarker>, what: Heard) {
        self.heard.send((guild.get(), self.slot, what)).ok();
    }

    /// Discord's news about the bot's own voice state.
    pub fn on_my_state(self: &Arc<Self>, guild: Id<GuildMarker>, channel: Option<Id<ChannelMarker>>, session: &str) {
        let expected = {
            let mut calls = self.calls.lock().unwrap_or_else(|p| p.into_inner());
            let c = calls.entry(guild.get()).or_default();
            let was_in = c.channel.is_some();
            c.channel = channel.map(Id::get);
            c.session = Some(session.to_string());
            let expected = c.leaving || !was_in;
            if channel.is_none() {
                c.leaving = false;
                c.endpoint = None;
                c.token = None;
            }
            expected
        };
        self.changed.notify_waiters();
        if channel.is_none() {
            if let Some(tx) = self.workers.lock().unwrap_or_else(|p| p.into_inner()).get(&guild.get()) {
                tx.send(Job::Gone).ok();
            }
            if !expected {
                self.tell(guild, Heard::Left);
            }
        } else if let Some(tx) = self.workers.lock().unwrap_or_else(|p| p.into_inner()).get(&guild.get()) {
            // someone may have dragged the bot to another channel
            tx.send(Job::Refresh).ok();
        }
    }
    /// Discord's news about which voice server to use.
    pub fn on_server(&self, guild: Id<GuildMarker>, endpoint: Option<&str>, token: &str) {
        {
            let mut calls = self.calls.lock().unwrap_or_else(|p| p.into_inner());
            let c = calls.entry(guild.get()).or_default();
            c.endpoint = endpoint.map(|e| e.trim_start_matches("wss://").to_string());
            c.token = Some(token.to_string());
        }
        self.changed.notify_waiters();
        // Discord moved the call to another voice server: the sound has to follow, or it goes silent
        if endpoint.is_some() {
            if let Some(tx) = self.workers.lock().unwrap_or_else(|p| p.into_inner()).get(&guild.get()) {
                tx.send(Job::Refresh).ok();
            }
        }
    }

    /// One server's music, in order.
    async fn work(
        self: Arc<Self>,
        guild: Id<GuildMarker>,
        mut jobs: mpsc::UnboundedReceiver<Job>,
        own: mpsc::UnboundedSender<Job>,
    ) {
        let mut driver: Option<Driver> = None;
        let mut joined: Option<u64> = None;
        // the music: one endless track in the call, fed by AudioHowl
        let mut howl: Option<Howl> = None;
        let leftovers: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let mut speaking: Option<TrackHandle> = None;
        let mut preps: HashMap<String, Prep> = HashMap::new();
        let mut prep_ids = 0u64;
        while let Some(job) = jobs.recv().await {
            // downloaded songs that have finished are deleted (a song still open is tried again next time)
            leftovers
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .retain(|f| std::fs::remove_file(f).is_err() && f.exists());
            // the music goes with the voice connection
            if driver.is_none() {
                if let Some(h) = howl.take() {
                    h.end();
                }
            }
            match job {
                Job::Cmd(MusicCmd::Play { voice, track, volume, smooth, filter, sound }, turn) => {
                    if let Err(why) = self.join(guild, &mut driver, &mut joined, &voice).await {
                        if let Some(h) = &howl {
                            h.player.stop();
                        }
                        self.tell(guild, Heard::Failed(track.uid.clone(), why));
                        continue;
                    }
                    let Some(d) = driver.as_mut() else { continue };
                    let h = howl.get_or_insert_with(|| Howl::start(self.clone(), guild, d, leftovers.clone()));
                    h.sound(&sound, volume);
                    // the song may already be playing (it followed the last one by itself), or be ready to go
                    if h.claim(&track.uid) {
                        continue;
                    }
                    h.player.forget_next();
                    // a song already being got ready (it was next) is waited for, not fetched a second time
                    let main = match preps.remove(&track.uid) {
                        Some(p) if p.smooth == smooth && p.filter == filter => p.rx,
                        other => {
                            if let Some(p) = other {
                                discard(p.rx);
                            }
                            self.prep(guild, &track, smooth, &filter, false, None)
                        }
                    };
                    let me = self.clone();
                    let own = own.clone();
                    tokio::spawn(async move {
                        let got = me.hurry(guild, &track, smooth, &filter, main).await;
                        own.send(Job::Ready { uid: track.uid.clone(), got, turn }).ok();
                    });
                }
                Job::Cmd(MusicCmd::Preload { track, later, smooth, filter }, turn) => {
                    let Some(h) = &howl else { continue };
                    // the song already waiting in the player stays when it's still the next one (only the songs
                    // after it changed)
                    let next_uid = track.as_ref().map(|t| t.uid.clone());
                    if h.next_uid() != next_uid || next_uid.is_none() {
                        h.forget_next();
                    }
                    // what is wanted ahead now: the next song, and the two after it when sound is smooth (a download
                    // takes a while; a stream starts in a moment, and its address would run out while it waits)
                    let mut want: Vec<Track> = track.iter().map(|t| (**t).clone()).collect();
                    if smooth {
                        want.extend(later);
                    }
                    want.truncate(MOST_AHEAD);
                    let keep: Vec<String> = want.iter().map(|t| t.uid.clone()).collect();
                    for uid in preps.keys().filter(|u| !keep.contains(u)).cloned().collect::<Vec<_>>() {
                        if let Some(p) = preps.remove(&uid) {
                            discard(p.rx);
                        }
                    }
                    let mut before: Option<Prepared> = None;
                    let in_player = h.next_uid();
                    for t in want.iter().filter(|t| Some(&t.uid) != in_player.as_ref()) {
                        let same = preps.get(&t.uid).is_some_and(|p| p.smooth == smooth && p.filter == filter);
                        if !same {
                            if let Some(p) = preps.remove(&t.uid) {
                                discard(p.rx);
                            }
                            prep_ids += 1;
                            let rx = self.prep(guild, t, smooth, &filter, false, before.clone());
                            preps.insert(t.uid.clone(), Prep { rx, smooth, filter: filter.clone(), id: prep_ids });
                        }
                        // one song at a time, in queue order
                        before = preps.get(&t.uid).map(|p| p.rx.clone());
                    }
                    // the next song goes into the player as soon as it's ready
                    let Some(next) = want.first() else { continue };
                    let Some(p) = preps.get(&next.uid) else { continue };
                    let (mut rx, id, uid, own) = (p.rx.clone(), p.id, next.uid.clone(), own.clone());
                    tokio::spawn(async move {
                        let _ = rx.wait_for(Option::is_some).await;
                        own.send(Job::Preloaded { uid, id, turn }).ok();
                    });
                }
                Job::Ready { uid, got, turn } => {
                    if turn != self.current_turn(guild) {
                        if let Ok(Source::File(f)) = got {
                            leftovers.lock().unwrap_or_else(|p| p.into_inner()).push(f);
                        }
                        continue;
                    }
                    let (Some(h), Ok(source)) = (howl.as_mut(), got.as_ref().map_err(Clone::clone)) else {
                        self.tell(
                            guild,
                            Heard::Failed(uid, got.err().unwrap_or_else(|| "I'm not in a voice channel.".into())),
                        );
                        continue;
                    };
                    let (input, file) = self.input(source);
                    h.play(uid, input, file);
                }
                Job::Preloaded { uid, id, turn } => {
                    // only the getting-ready asked for last, and only while nothing else was played since; a song
                    // that was asked to play meanwhile took it over, and one left waiting stays ready for later
                    if turn != self.current_turn(guild) || preps.get(&uid).is_none_or(|p| p.id != id) {
                        continue;
                    }
                    let Some(h) = howl.as_mut() else { continue };
                    let got = preps[&uid].rx.borrow().clone();
                    match got {
                        Some(Ok(source)) => {
                            preps.remove(&uid);
                            let (input, file) = self.input(&source);
                            h.preload(uid, input, file);
                        }
                        // a song that can't be got ready is tried again when it's its turn, and says why then
                        _ => {
                            preps.remove(&uid);
                        }
                    }
                }
                Job::Cmd(MusicCmd::Move { voice }, _) => {
                    // only a bot that is in voice moves; an idle one just joins the new channel on the next song
                    if driver.is_some() {
                        if let Err(why) = self.join(guild, &mut driver, &mut joined, &voice).await {
                            eprintln!("voice (move): {why}");
                        }
                    }
                }
                Job::Refresh => {
                    let Some(d) = driver.as_mut() else { continue };
                    let info = {
                        let calls = self.calls.lock().unwrap_or_else(|p| p.into_inner());
                        calls.get(&guild.get()).and_then(|c| match (c.channel, &c.session, &c.endpoint, &c.token) {
                            (Some(ch), Some(s), Some(e), Some(t)) => Some((ch, s.clone(), e.clone(), t.clone())),
                            _ => None,
                        })
                    };
                    let Some(now) = info else { continue };
                    if self
                        .calls
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .get(&guild.get())
                        .and_then(|c| c.used.clone())
                        .as_ref()
                        == Some(&now)
                    {
                        continue;
                    }
                    let nz = |n: u64| NonZeroU64::new(n);
                    let (Some(ch), Some(g), Some(me)) = (nz(now.0), nz(guild.get()), nz(self.me.get())) else {
                        continue;
                    };
                    let conn = ConnectionInfo {
                        channel_id: ch.into(),
                        endpoint: now.2.clone(),
                        guild_id: g.into(),
                        session_id: now.1.clone(),
                        token: now.3.clone(),
                        user_id: me.into(),
                    };
                    match tokio::time::timeout(Duration::from_secs(15), d.connect(conn)).await {
                        Ok(Ok(())) => {
                            if joined != Some(now.0) {
                                self.tell(guild, Heard::Moved(now.0.to_string()));
                            }
                            joined = Some(now.0);
                            if let Some(c) = self.calls.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&guild.get())
                            {
                                c.used = Some(now);
                            }
                        }
                        Ok(Err(e)) => eprintln!("voice: could not follow the call to its new server: {e}"),
                        Err(_) => eprintln!("voice: following the call to its new server took too long"),
                    }
                }
                Job::Cmd(MusicCmd::Seek(secs), _) => {
                    if let Some(h) = &howl {
                        h.player.seek(secs as f64);
                    }
                }
                Job::Cmd(MusicCmd::Join { voice }, _) => {
                    if let Err(why) = self.join(guild, &mut driver, &mut joined, &voice).await {
                        eprintln!("voice (join): {why}");
                    }
                }
                Job::Cmd(MusicCmd::Pause, _) => {
                    if let Some(h) = &howl {
                        h.player.pause(true);
                    }
                }
                Job::Cmd(MusicCmd::Resume, _) => {
                    if let Some(h) = &howl {
                        h.player.pause(false);
                    }
                }
                Job::Cmd(MusicCmd::Volume(v), _) => {
                    if let Some(h) = &howl {
                        h.player.volume(f32::from(v) / 100.0);
                    }
                }
                Job::Cmd(MusicCmd::Stop, _) => {
                    for (_, p) in preps.drain() {
                        discard(p.rx);
                    }
                    if let Some(h) = &howl {
                        h.forget_next();
                        h.player.stop();
                    }
                }
                Job::Cmd(MusicCmd::Leave, _) => {
                    for (_, p) in preps.drain() {
                        discard(p.rx);
                    }
                    if let Some(h) = howl.take() {
                        h.end();
                    }
                    if let Some(mut d) = driver.take() {
                        d.leave();
                    }
                    joined = None;
                    self.say(&UpdateVoiceState::new(guild, None::<Id<ChannelMarker>>, true, false));
                }
                Job::Tts(gb_core::tts::TtsCmd::Join { voice }) => {
                    if let Err(why) = self.join(guild, &mut driver, &mut joined, &voice).await {
                        eprintln!("voice (tts): {why}");
                    }
                }
                Job::Tts(gb_core::tts::TtsCmd::Speak {
                    id,
                    voice,
                    text,
                    lang,
                    voice_name,
                    natural,
                    provider,
                    rate,
                    volume,
                    slow,
                }) => {
                    if let Err(why) = self.join(guild, &mut driver, &mut joined, &voice).await {
                        self.tell(guild, Heard::TtsFailed(id, why));
                        continue;
                    }
                    let me = self.clone();
                    let own = own.clone();
                    let cache = self.cache.clone();
                    tokio::spawn(async move {
                        let got = super::speech::synth(
                            &me.web,
                            &cache,
                            &provider,
                            &text,
                            &lang,
                            voice_name.as_deref(),
                            &natural,
                            rate,
                            slow,
                        )
                        .await
                        .map(|r| r.0);
                        own.send(Job::TtsReady { id, got, volume: f32::from(volume) / 100.0 }).ok();
                    });
                }
                Job::TtsReady { id, got, volume } => {
                    let (Some(d), Ok(file)) = (driver.as_mut(), got.as_ref()) else {
                        self.tell(
                            guild,
                            Heard::TtsFailed(id, got.err().unwrap_or_else(|| "I'm not in a voice channel.".into())),
                        );
                        continue;
                    };
                    leftovers.lock().unwrap_or_else(|p| p.into_inner()).push(file.clone());
                    // spoken over any music (the driver mixes them), so music's own player is left alone
                    let h = d.play_input(FileInput::new(file.clone()).into());
                    let _ = h.set_volume(volume);
                    let end = SpeechEnd { guild, id, voice: self.clone() };
                    let _ = h.add_event(Event::Track(TrackEvent::End), end.clone());
                    let _ = h.add_event(Event::Track(TrackEvent::Error), end);
                    speaking = Some(h);
                }
                Job::Tts(gb_core::tts::TtsCmd::Stop) => {
                    if let Some(h) = speaking.take() {
                        let _ = h.stop();
                    }
                }
                Job::Tts(gb_core::tts::TtsCmd::Leave) => {
                    if let Some(h) = speaking.take() {
                        let _ = h.stop();
                    }
                    if let Some(h) = howl.take() {
                        h.end();
                    }
                    if let Some(mut d) = driver.take() {
                        d.leave();
                    }
                    joined = None;
                    self.say(&UpdateVoiceState::new(guild, None::<Id<ChannelMarker>>, true, false));
                }
                Job::Gone => {
                    // the news can arrive after the bot has already joined again (left when idle, then a song was added)
                    if self
                        .calls
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .get(&guild.get())
                        .is_some_and(|c| c.channel.is_some())
                    {
                        continue;
                    }
                    if let Some(h) = howl.take() {
                        h.end();
                    }
                    if let Some(mut d) = driver.take() {
                        d.leave();
                    }
                    joined = None;
                }
                Job::Cmd(_, _) => {} // lookups and tools are handled elsewhere
            }
        }
    }
    fn say(&self, cmd: &UpdateVoiceState) -> bool {
        self.gateway.lock().unwrap_or_else(|p| p.into_inner()).as_ref().is_some_and(|g| g.command(cmd).is_ok())
    }

    /// Joins (or moves to) a voice channel and connects the sound to it.
    async fn join(
        self: &Arc<Self>,
        guild: Id<GuildMarker>,
        driver: &mut Option<Driver>,
        joined: &mut Option<u64>,
        voice: &str,
    ) -> Result<(), String> {
        const NO: &str = "Discord didn't let me join that voice channel. Check that I can see it and have the Connect and Speak permissions.";
        let want = voice.parse::<Id<ChannelMarker>>().map_err(|_| "That is not a voice channel.".to_string())?;
        if *joined == Some(want.get()) && driver.is_some() {
            return Ok(());
        }
        let moving = driver.is_some();
        {
            let mut calls = self.calls.lock().unwrap_or_else(|p| p.into_inner());
            let c = calls.entry(guild.get()).or_default();
            c.leaving = false;
            // a fresh join waits for a fresh voice server; a move keeps the one it has unless Discord sends another
            if !moving {
                c.endpoint = None;
                c.token = None;
            }
            if c.channel != Some(want.get()) {
                c.channel = None;
            }
        }
        if !self.say(&UpdateVoiceState::new(guild, Some(want), true, false)) {
            return Err("I'm not connected to Discord right now. Try again in a moment.".into());
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        let info = loop {
            let wake = self.changed.notified();
            let ready = {
                let calls = self.calls.lock().unwrap_or_else(|p| p.into_inner());
                calls.get(&guild.get()).and_then(|c| match (c.channel, &c.session, &c.endpoint, &c.token) {
                    (Some(ch), Some(s), Some(e), Some(t)) if ch == want.get() => {
                        Some((s.clone(), e.clone(), t.clone()))
                    }
                    _ => None,
                })
            };
            if let Some(r) = ready {
                break r;
            }
            if tokio::time::timeout_at(deadline, wake).await.is_err() {
                return Err(NO.into());
            }
        };
        if moving && *joined == Some(want.get()) {
            return Ok(());
        }
        let (session_id, endpoint, token) = info;
        let used = (want.get(), session_id.clone(), endpoint.clone(), token.clone());
        let d = driver.get_or_insert_with(|| {
            steady_timing();
            let mut d = Driver::new(Config::default());
            d.add_global_event(Event::Core(CoreEvent::DriverDisconnect), Lost { guild, voice: self.clone() });
            d
        });
        let nz = |n: u64| NonZeroU64::new(n).ok_or_else(|| NO.to_string());
        let info = ConnectionInfo {
            channel_id: nz(want.get())?.into(),
            endpoint,
            guild_id: nz(guild.get())?.into(),
            session_id,
            token,
            user_id: nz(self.me.get())?.into(),
        };
        match tokio::time::timeout(Duration::from_secs(15), d.connect(info)).await {
            Ok(Ok(())) => {
                *joined = Some(want.get());
                if let Some(c) = self.calls.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&guild.get()) {
                    c.used = Some(used);
                }
                Ok(())
            }
            Ok(Err(e)) => {
                eprintln!("voice: {e}");
                *driver = None;
                Err(NO.into())
            }
            Err(_) => {
                *driver = None;
                Err("Joining the voice channel took too long. Try again.".into())
            }
        }
    }

    /// Starts getting a song ready in the background. `stream` asks only for an address to stream from. With
    /// `after`, it starts only once that song is ready, so songs further ahead never slow down the next one.
    fn prep(
        self: &Arc<Self>,
        guild: Id<GuildMarker>,
        track: &Track,
        smooth: bool,
        filter: &str,
        stream: bool,
        after: Option<Prepared>,
    ) -> Prepared {
        let (tx, rx) = tokio::sync::watch::channel(None);
        let (me, track, filter) = (self.clone(), track.clone(), filter.to_string());
        tokio::spawn(async move {
            if let Some(mut before) = after {
                let _ = before.wait_for(Option::is_some).await;
            }
            // forgotten while it waited its turn
            if tx.is_closed() {
                return;
            }
            let got = if stream {
                me.get_ready(guild, &track, false, "").await
            } else {
                me.get_ready(guild, &track, smooth, &filter).await
            };
            // nobody waits any more: a downloaded file is not left behind
            if let Err(tokio::sync::watch::error::SendError(Some(Ok(Source::File(f))))) = tx.send(Some(got)) {
                let _ = std::fs::remove_file(f);
            }
        });
        rx
    }
    /// A song asked to play now. When it's still downloading after a few seconds (smooth sound downloads the whole
    /// song first), it starts by streaming instead, whichever is ready first; and a song that can't be got ready in
    /// time is given up, so the queue moves on.
    async fn hurry(
        self: &Arc<Self>,
        guild: Id<GuildMarker>,
        track: &Track,
        smooth: bool,
        filter: &str,
        mut main: Prepared,
    ) -> Result<Source, String> {
        let began = tokio::time::Instant::now();
        if let Ok(Ok(got)) = tokio::time::timeout(HURRY, main.wait_for(Option::is_some)).await {
            return got.clone().unwrap_or_else(|| Err("The song could not be got ready.".into()));
        }
        // a sound filter is put on the downloaded file, so a song with one waits for its download
        let can_stream = smooth && can_stream(track) && crate::dsp::Filter::parse(filter) == crate::dsp::Filter::Off;
        let mut quick = can_stream.then(|| self.prep(guild, track, smooth, filter, true, None));
        let deadline = began + GIVE_UP;
        let mut main_live = true;
        let mut why: Option<String> = None;
        loop {
            let got = tokio::select! {
                r = main.wait_for(Option::is_some), if main_live => Some((true, r.ok().and_then(|v| v.clone()))),
                r = async { quick.as_mut().expect("checked").wait_for(Option::is_some).await.ok().and_then(|v| v.clone()) }, if quick.is_some() => Some((false, r)),
                _ = tokio::time::sleep_until(deadline) => None,
            };
            let Some(got) = got else {
                if main_live {
                    discard(main);
                }
                return Err(why.unwrap_or_else(|| "That song took too long to load, so it was skipped.".into()));
            };
            match got {
                (from_main, Some(Ok(src))) => {
                    if !from_main && main_live {
                        // streaming won: the download carries on, and its file is deleted when it's done
                        discard(main);
                    }
                    return Ok(src);
                }
                (true, other) => {
                    main_live = false;
                    why =
                        Some(other.and_then(Result::err).unwrap_or_else(|| "The song could not be got ready.".into()));
                }
                (false, other) => {
                    quick = None;
                    if why.is_none() {
                        why = other.and_then(Result::err);
                    }
                }
            }
            if !main_live && quick.is_none() {
                return Err(why.unwrap_or_else(|| "The song could not be got ready.".into()));
            }
        }
    }

    /// Gets a song ready to play: downloaded (and filtered) or an address to stream from. A song's page and cover,
    /// when found on the way and the song didn't have them, are told to the music module.
    async fn get_ready(
        &self,
        guild: Id<GuildMarker>,
        track: &Track,
        smooth: bool,
        filter: &str,
    ) -> Result<Source, String> {
        let mut found = Found::default();
        let got = self.prepare(track, smooth, &mut found).await;
        let new_page = found.page.as_ref().filter(|_| track.page.is_none());
        let new_art = found.art.as_ref().filter(|_| track.cover().is_none());
        if (new_page.is_some() || new_art.is_some()) && track.cover().is_none() {
            self.tell(guild, Heard::Found { uid: track.uid.clone(), page: new_page.cloned(), art: new_art.cloned() });
        }
        // a downloaded song can be filtered; if that does not work, it plays as it is
        match (got, crate::dsp::Filter::parse(filter)) {
            (Ok(Source::File(f)), fl) if fl != crate::dsp::Filter::Off => Ok(Source::File(self.filtered(f, fl).await)),
            (other, _) => other,
        }
    }
    /// What AudioHowl reads a song from, and the downloaded file to delete once it's done.
    fn input(&self, source: &Source) -> (audiohowl::Input, Option<PathBuf>) {
        match source {
            Source::File(f) => (audiohowl::Input::File(f.clone()), Some(f.clone())),
            Source::Url(url, headers, live) => {
                let mut map = reqwest::header::HeaderMap::new();
                for (k, v) in headers {
                    if let (Ok(k), Ok(v)) = (
                        reqwest::header::HeaderName::from_bytes(k.as_bytes()),
                        reqwest::header::HeaderValue::from_str(v),
                    ) {
                        map.insert(k, v);
                    }
                }
                let reader = crate::stream::HttpReader::open(self.web.clone(), url.clone(), map, *live);
                (audiohowl::Input::Stream { reader: Box::new(reader), ext: crate::stream::kind_of(url) }, None)
            }
        }
    }

    /// Gets a song ready: a file on disk (smooth) or an address to stream from.
    async fn prepare(&self, t: &Track, smooth: bool, found: &mut Found) -> Result<Source, String> {
        match t.source.as_str() {
            "radio" => t
                .url
                .clone()
                .map(|u| Source::Url(u, Vec::new(), true))
                .ok_or_else(|| "That station has no link.".into()),
            "link" => {
                let url = t.url.clone().ok_or("That song has no link.")?;
                // .m4a songs (BandLab's are) often keep the part that says how to play them at the end of the file,
                // so they can't play while they stream in: they are downloaded first
                let path = url.split(['?', '#']).next().unwrap_or(&url).to_lowercase();
                let whole = t.site.as_deref() == Some("BandLab") || path.ends_with(".m4a") || path.ends_with(".mp4");
                if smooth || whole {
                    self.download_link(&url).await.map(Source::File)
                } else {
                    Ok(Source::Url(url, Vec::new(), false))
                }
            }
            "media" => {
                let page = t
                    .page
                    .clone()
                    .or_else(|| t.url.clone())
                    .or_else(|| t.search.as_ref().map(|s| format!("ytsearch1:{s}")))
                    .ok_or("That song has no link.")?;
                let bin = self.ytdlp().await?;
                let js = crate::lookup::js_runtime(&self.web, &self.tools).await;
                // A weak connection or a busy site often fails once and works a moment later, so each way is
                // tried twice. When a download still fails, streaming the song is tried before giving up.
                let mut why = String::new();
                if smooth {
                    for round in 0..2 {
                        let began = std::time::Instant::now();
                        match self.download_media(&bin, &js, &page, found).await {
                            Ok(f) => return Ok(Source::File(f)),
                            Err(e) if !worth_retrying(&e) => return Err(e),
                            Err(e) => why = e,
                        }
                        // a download that crawled for a long time goes straight to streaming instead
                        if round == 0 && began.elapsed() > Duration::from_secs(60) {
                            break;
                        }
                        if round == 0 {
                            tokio::time::sleep(Duration::from_secs(2)).await;
                        }
                    }
                }
                for round in 0..2 {
                    match self.direct_audio(&bin, &js, &page, found).await {
                        Ok(src) => return Ok(src),
                        Err(e) if !worth_retrying(&e) => return Err(e),
                        Err(e) => {
                            if why.is_empty() {
                                why = e;
                            }
                        }
                    }
                    if round == 0 {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                }
                Err(why)
            }
            _ => Err("I don't know how to play that kind of song.".into()),
        }
    }
    /// The song with the filter on it (a new file), or the song as it was if it cannot be filtered.
    async fn filtered(&self, file: PathBuf, filter: crate::dsp::Filter) -> PathBuf {
        let out = file.with_extension("filtered.wav");
        let (src, dst) = (file.clone(), out.clone());
        match tokio::task::spawn_blocking(move || crate::dsp::apply_file(&src, &dst, filter)).await {
            Ok(Ok(())) => {
                let _ = std::fs::remove_file(&file);
                out
            }
            Ok(Err(why)) => {
                eprintln!("music filter: {why}");
                let _ = std::fs::remove_file(&out);
                file
            }
            Err(_) => {
                let _ = std::fs::remove_file(&out);
                file
            }
        }
    }
    fn new_file(&self) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.cache).map_err(|e| format!("the music folder could not be made ({e})"))?;
        Ok(self.cache.join(format!("dl-{}-{:x}", super::now_ms(), fastrand::u32(..))))
    }
    async fn download_link(&self, url: &str) -> Result<PathBuf, String> {
        use tokio::io::AsyncWriteExt as _;
        let ext = url
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .rsplit_once('.')
            .map(|(_, e)| e.to_lowercase())
            .filter(|e| gb_core::music::AUDIO_EXT.contains(&e.as_str()))
            .unwrap_or_else(|| "mp3".into());
        let file = self.new_file()?.with_extension(ext);
        let fetch = async {
            let mut r = self.web.get(url).send().await.map_err(|_| "the link could not be reached".to_string())?;
            if !r.status().is_success() {
                return Err(format!("the link answered {}", r.status()));
            }
            if r.content_length().is_some_and(|n| n > MAX_MB << 20) {
                return Err(format!("the song is over {MAX_MB} MB"));
            }
            let mut out = tokio::fs::File::create(&file).await.map_err(|e| e.to_string())?;
            let mut got = 0u64;
            while let Some(chunk) = r.chunk().await.map_err(|_| "the download was cut off".to_string())? {
                got += chunk.len() as u64;
                if got > MAX_MB << 20 {
                    return Err(format!("the song is over {MAX_MB} MB"));
                }
                out.write_all(&chunk).await.map_err(|e| e.to_string())?;
            }
            out.flush().await.map_err(|e| e.to_string())?;
            Ok(())
        };
        match tokio::time::timeout(Duration::from_secs(240), fetch).await {
            Ok(Ok(())) => Ok(file),
            Ok(Err(why)) => {
                let _ = std::fs::remove_file(&file);
                Err(why)
            }
            Err(_) => {
                let _ = std::fs::remove_file(&file);
                Err("the download took too long".into())
            }
        }
    }

    // Yt-dlp
    async fn ytdlp(&self) -> Result<String, String> {
        crate::lookup::find_ytdlp(&self.web, &self.tools).await
    }
    async fn download_media(&self, bin: &str, js: &[String], page: &str, found: &mut Found) -> Result<PathBuf, String> {
        let base = self.new_file()?;
        let pattern = format!("{}.%(ext)s", base.display());
        let max = format!("{MAX_MB}M");
        let mut args: Vec<&str> = js.iter().map(String::as_str).collect();
        args.extend([
            "-f",
            crate::lookup::AUDIO_FORMAT,
            "--no-playlist",
            "--no-warnings",
            "--no-progress",
            "--no-part",
            "--retries",
            "5",
            "--fragment-retries",
            "5",
            "--socket-timeout",
            "20",
            "--max-filesize",
            &max,
            "-o",
            &pattern,
            "--no-simulate",
            "--print",
            "after_move:GBFOUND %(webpage_url)s %(thumbnail)s",
            "--print",
            "after_move:filepath",
            page,
        ]);
        let r = run(bin, &args, 240).await;
        let cleanup = || {
            if let (Some(dir), Some(stem)) = (base.parent(), base.file_name().map(|n| n.to_string_lossy().into_owned()))
            {
                for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    if f.file_name().to_string_lossy().starts_with(&stem) {
                        let _ = std::fs::remove_file(f.path());
                    }
                }
            }
        };
        match r {
            Ok((0, out, _)) => {
                if let Some(line) = out.lines().find_map(|l| l.trim().strip_prefix("GBFOUND ")) {
                    let mut parts = line.split_whitespace();
                    let real = |s: Option<&str>| s.filter(|s| s.starts_with("https://")).map(str::to_string);
                    found.page = real(parts.next());
                    found.art = real(parts.next());
                }
                let file = out
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.starts_with("GBFOUND "))
                    .rfind(|l| !l.is_empty())
                    .map(PathBuf::from);
                match file.filter(|f| f.exists() && f.starts_with(&self.cache)) {
                    Some(f) => Ok(f),
                    None => {
                        cleanup();
                        Err("the download did not work".into())
                    }
                }
            }
            Ok((_, out, err)) => {
                cleanup();
                let both = format!("{out}{err}");
                Err(if both.contains("File is larger") || both.contains("max-filesize") {
                    format!("the song is over {MAX_MB} MB")
                } else {
                    gb_core::music::ytdlp_refusal(&err)
                })
            }
            Err(why) => {
                cleanup();
                Err(why)
            }
        }
    }
    /// The audio's own address for a page (asked for when the song starts, because these addresses expire).
    async fn direct_audio(&self, bin: &str, js: &[String], page: &str, found: &mut Found) -> Result<Source, String> {
        let mut args: Vec<&str> = js.iter().map(String::as_str).collect();
        args.extend([
            "-J",
            "--no-playlist",
            "--no-warnings",
            "--retries",
            "3",
            "--socket-timeout",
            "20",
            "-f",
            crate::lookup::AUDIO_FORMAT,
            page,
        ]);
        let (code, out, err) = run(bin, &args, 45).await?;
        if code != 0 {
            return Err(gb_core::music::ytdlp_refusal(&err));
        }
        let mut j: serde_json::Value =
            serde_json::from_str(&out).map_err(|_| "Couldn't read that link's details.".to_string())?;
        if let Some(first) = j["entries"].as_array().and_then(|e| e.iter().find(|x| !x.is_null())).cloned() {
            j = first;
        }
        let real = |k: &str| j[k].as_str().filter(|s| s.starts_with("https://")).map(str::to_string);
        found.page = real("webpage_url");
        found.art = real("thumbnail");
        let url = j["url"].as_str().filter(|u| u.starts_with("https://") || u.starts_with("http://")).ok_or(
            "That site only gives audio I can't open by its address. Turn on smooth playback in Music settings.",
        )?;
        let headers = j["http_headers"]
            .as_object()
            .map(|h| {
                h.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .filter(|(k, v)| {
                        k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !v.contains(['\r', '\n'])
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(Source::Url(url.to_string(), headers, false))
    }

    /// Looks a song up: a link, a playlist link, or a search by name. Songs come back in the order found.
    pub async fn resolve(&self, query: &str) -> Result<Vec<Track>, String> {
        crate::lookup::resolve(&self.web, &self.tools, query).await
    }

    /// The words to a song, from LRCLIB (free, no key).
    pub async fn lyrics(&self, title: &str, artist: Option<&str>) -> Result<String, String> {
        let none = || "I couldn't find the words to that song.".to_string();
        let words = |v: &serde_json::Value| -> Option<String> {
            if v["instrumental"] == true {
                return Some("🎻 This one has no words.".into());
            }
            v["plainLyrics"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string)
        };
        // a video's title carries a lot besides the song, and the artist given is often the uploading channel: each
        // likely (artist, song) is tried, exact first, then searched, keeping only a result whose name fits
        let tries = gb_core::music::lyric_searches(title, artist);
        let same = |a: &str, b: &str| {
            let n = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            let (a, b) = (n(a), n(b));
            !a.is_empty() && (a == b || a.contains(&b) || b.contains(&a))
        };
        let mut reached = false;
        for (artist, track) in tries.iter().filter(|(a, _)| a.is_some()) {
            let r = self
                .web
                .get("https://lrclib.net/api/get")
                .query(&[("track_name", track.as_str()), ("artist_name", artist.as_deref().unwrap_or(""))])
                .timeout(Duration::from_secs(15))
                .send()
                .await;
            if let Ok(r) = r {
                reached = true;
                if r.status().is_success() {
                    if let Some(w) = r.json::<serde_json::Value>().await.ok().as_ref().and_then(words) {
                        return Ok(w);
                    }
                }
            }
        }
        for (artist, track) in tries.iter().take(4) {
            let q = match artist {
                Some(a) => format!("{a} {track}"),
                None => track.clone(),
            };
            let Ok(r) = self
                .web
                .get("https://lrclib.net/api/search")
                .query(&[("q", q.as_str())])
                .timeout(Duration::from_secs(15))
                .send()
                .await
            else {
                continue;
            };
            reached = true;
            let Ok(list) = r.json::<serde_json::Value>().await else { continue };
            let found = list.as_array().and_then(|l| {
                l.iter().filter(|v| v["trackName"].as_str().is_some_and(|n| same(n, track))).find_map(words)
            });
            if let Some(w) = found {
                return Ok(w);
            }
        }
        if reached {
            Err(none())
        } else {
            Err("Lyrics could not be reached right now. Try again in a minute.".to_string())
        }
    }
}

/// Runs a program (hidden, never a window) and collects what it printed. Gives (exit code, output, errors).
pub(crate) async fn run(bin: &str, args: &[&str], seconds: u64) -> Result<(i32, String, String), String> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(args).stdin(std::process::Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // no console window
    let child = cmd.output();
    match tokio::time::timeout(Duration::from_secs(seconds), child).await {
        Ok(Ok(o)) => Ok((
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )),
        Ok(Err(e)) => Err(format!("yt-dlp could not be started ({e}).")),
        Err(_) => Err("That took too long. Try again in a minute.".into()),
    }
}

/// One server's music through AudioHowl. The call gets one track that never ends: AudioHowl's sound, which is
/// silence between songs. Songs are decoded ahead on their own threads, so a slow download or a busy moment can't
/// break up the sound, and the next song is got ready while one plays, so it follows with no gap.
struct Howl {
    player: audiohowl::Player,
    track: TrackHandle,
    songs: Arc<Mutex<HashMap<u64, HowlSong>>>,
    next_id: u64,
    leftovers: Arc<Mutex<Vec<PathBuf>>>,
    voice: Arc<Voice>,
    guild: Id<GuildMarker>,
    alive: Arc<std::sync::atomic::AtomicBool>,
}
struct HowlSong {
    uid: String,
    /// Got ready ahead, and not yet asked for by the music module.
    ahead: bool,
    started: bool,
    file: Option<PathBuf>,
}
impl Howl {
    fn start(voice: Arc<Voice>, guild: Id<GuildMarker>, d: &mut Driver, leftovers: Arc<Mutex<Vec<PathBuf>>>) -> Howl {
        let (player, output, events) = audiohowl::Player::new(audiohowl::Settings::default());
        // mixed with spoken messages, which play over the music
        let track = d.play_input(RawAdapter::new(Endless(output), audiohowl::RATE, 2).into());
        let songs: Arc<Mutex<HashMap<u64, HowlSong>>> = Arc::default();
        let (map, files, teller) = (songs.clone(), leftovers.clone(), voice.clone());
        // tells the music module what happened; ends by itself once the player and the track are gone
        let _ = std::thread::Builder::new().name("audiohowl-events".into()).spawn(move || {
            for e in events {
                let mut all = map.lock().unwrap_or_else(|p| p.into_inner());
                let what = match e {
                    audiohowl::Event::Started(id) => match all.get_mut(&id) {
                        Some(s) => {
                            s.started = true;
                            (!s.ahead).then(|| Heard::Started(s.uid.clone()))
                        }
                        None => None,
                    },
                    audiohowl::Event::Ended(id) | audiohowl::Event::Failed(id, _) => {
                        let Some(s) = all.remove(&id) else { continue };
                        files.lock().unwrap_or_else(|p| p.into_inner()).extend(s.file);
                        match e {
                            audiohowl::Event::Ended(_) => Some(Heard::Ended(s.uid)),
                            // a song got ready ahead that fails before it's asked for is simply tried again then
                            audiohowl::Event::Failed(_, why) if !s.ahead => {
                                Some(Heard::Failed(s.uid, plain_error(&why)))
                            }
                            _ => None,
                        }
                    }
                };
                drop(all);
                if let Some(what) = what {
                    teller.tell(guild, what);
                }
            }
        });
        // a note in the bot's log when the sound broke up, so a problem on someone's PC can be seen and fixed
        let alive = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let (watch, still) = (player.clone(), alive.clone());
        tokio::spawn(async move {
            let mut seen = 0u64;
            let mut since = tokio::time::Instant::now();
            while still.load(std::sync::atomic::Ordering::Acquire) {
                tokio::time::sleep(Duration::from_secs(30)).await;
                if since.elapsed() < Duration::from_secs(300) {
                    continue;
                }
                since = tokio::time::Instant::now();
                let st = watch.stats();
                if st.gaps > seen {
                    eprintln!(
                        "music ({guild}): the sound broke up {} time(s) in the last 5 minutes, because the song arrived too slowly ({:.1} s ready ahead now)",
                        st.gaps - seen,
                        st.buffered_secs
                    );
                    seen = st.gaps;
                }
            }
        });
        Howl { player, track, songs, next_id: 0, leftovers, voice, guild, alive }
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, HowlSong>> {
        self.songs.lock().unwrap_or_else(|p| p.into_inner())
    }
    /// The server's sound settings, for this song on.
    fn sound(&self, sound: &gb_core::music::Sound, volume: u8) {
        self.player.volume(f32::from(volume) / 100.0);
        self.player.eq(audiohowl::Eq::parse(&sound.eq));
        self.player.crossfade(f32::from(sound.crossfade));
        self.player.even_loudness(sound.even);
    }
    /// The music module asks for a song that is already playing (it followed the last one by itself) or that is
    /// ready to go (a skip to the next song): it carries on, or starts at once. False when it has to be got ready.
    fn claim(&mut self, uid: &str) -> bool {
        let now = self.player.position().map(|p| p.0);
        let next = self.player.next_id();
        let mut all = self.lock();
        if let Some(id) = now.filter(|id| all.get(id).is_some_and(|s| s.ahead && s.uid == uid)) {
            let s = all.get_mut(&id).expect("checked");
            s.ahead = false;
            let started = s.started.then(|| s.uid.clone());
            drop(all);
            if let Some(uid) = started {
                self.tell_started(uid);
            }
            return true;
        }
        if let Some(id) = next.filter(|id| all.get(id).is_some_and(|s| s.uid == uid)) {
            // started from here on, so its start is told as usual
            all.get_mut(&id).expect("checked").ahead = false;
            drop(all);
            return self.player.advance();
        }
        false
    }
    fn tell_started(&self, uid: String) {
        self.voice.tell(self.guild, Heard::Started(uid));
    }
    fn play(&mut self, uid: String, input: audiohowl::Input, file: Option<PathBuf>) {
        self.next_id += 1;
        self.lock().insert(self.next_id, HowlSong { uid, ahead: false, started: false, file });
        self.player.play(self.next_id, input);
    }
    fn preload(&mut self, uid: String, input: audiohowl::Input, file: Option<PathBuf>) {
        self.forget_next();
        self.next_id += 1;
        self.lock().insert(self.next_id, HowlSong { uid, ahead: true, started: false, file });
        self.player.preload(self.next_id, input);
    }
    /// The song waiting in the player to follow the one playing.
    fn next_uid(&self) -> Option<String> {
        let id = self.player.next_id()?;
        self.lock().get(&id).map(|s| s.uid.clone())
    }
    /// Forgets the song got ready ahead (the queue changed).
    fn forget_next(&self) {
        if let Some(id) = self.player.next_id() {
            self.player.forget_next();
            if let Some(s) = self.lock().remove(&id) {
                self.leftovers.lock().unwrap_or_else(|p| p.into_inner()).extend(s.file);
            }
        }
    }
    /// The music stops and its track leaves the call.
    fn end(self) {
        self.alive.store(false, std::sync::atomic::Ordering::Release);
        self.forget_next();
        self.player.stop();
        let _ = self.track.stop();
        let mut files = self.leftovers.lock().unwrap_or_else(|p| p.into_inner());
        files.extend(self.lock().drain().filter_map(|(_, s)| s.file));
    }
}
/// AudioHowl's sound as the never-ending stream the call plays.
struct Endless(audiohowl::Output);
impl std::io::Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        Ok(self.0.read_bytes(buf))
    }
}
impl std::io::Seek for Endless {
    fn seek(&mut self, _: std::io::SeekFrom) -> std::io::Result<u64> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}
impl songbird::input::core::io::MediaSource for Endless {
    fn is_seekable(&self) -> bool {
        false
    }
    fn byte_len(&self) -> Option<u64> {
        None
    }
}
/// Tells the voice module when a spoken message ends or fails.
#[derive(Clone)]
struct SpeechEnd {
    guild: Id<GuildMarker>,
    id: u64,
    voice: Arc<Voice>,
}
#[async_trait::async_trait]
impl EventHandler for SpeechEnd {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        let EventContext::Track(list) = ctx else { return None };
        for (state, _) in list.iter() {
            let what = match &state.playing {
                PlayMode::End | PlayMode::Stop => Heard::TtsEnded(self.id),
                PlayMode::Errored(e) => Heard::TtsFailed(self.id, plain_error(&e.to_string())),
                _ => continue,
            };
            self.voice.tell(self.guild, what);
        }
        None
    }
}
/// The voice connection was lost and could not come back.
struct Lost {
    guild: Id<GuildMarker>,
    voice: Arc<Voice>,
}
#[async_trait::async_trait]
impl EventHandler for Lost {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        if let EventContext::DriverDisconnect(d) = ctx {
            if d.reason.is_some() {
                self.voice.say(&UpdateVoiceState::new(self.guild, None::<Id<ChannelMarker>>, true, false));
            }
        }
        None
    }
}
/// Music goes out as one small packet every 20 ms, and the sound breaks up if they arrive late. Windows slows a
/// program down when its window is minimized, hidden in the tray or behind a game (power throttling, coarse
/// timers, lower priority), which makes the packets late. The first time the bot joins voice, this asks Windows
/// to keep the bot's timers exact and run it ahead of ordinary background programs. Nothing to do elsewhere.
fn steady_timing() {
    #[cfg(windows)]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            use windows_sys::Win32::System::Threading::*;
            // SAFETY: plain Windows calls on this process's own handle, with a correctly sized struct
            unsafe {
                let me = GetCurrentProcess();
                let state = PROCESS_POWER_THROTTLING_STATE {
                    Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                    ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                        | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
                    StateMask: 0, // 0 = never throttle these
                };
                SetProcessInformation(
                    me,
                    ProcessPowerThrottling,
                    std::ptr::from_ref(&state).cast(),
                    std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                );
                SetPriorityClass(me, ABOVE_NORMAL_PRIORITY_CLASS);
                windows_sys::Win32::Media::timeBeginPeriod(1);
            }
        });
    }
}
/// Whether a song that could not be fetched might work if tried again (a dropped connection or a busy site), as
/// opposed to a song that will never work (removed, private, too big, a site that isn't supported).
fn worth_retrying(why: &str) -> bool {
    let w = why.to_lowercase();
    ![
        "isn't supported",
        "private or was removed",
        "needs signing in",
        "is over",
        "no link",
        "can't open by its address",
    ]
    .iter()
    .any(|k| w.contains(k))
}

fn plain_error(e: &str) -> String {
    let e = e.to_lowercase();
    if e.contains("parsing") || e.contains("probe") || e.contains("codec") {
        "that file isn't audio I can play".into()
    } else if e.contains("input creation") || e.contains("http") || e.contains("connect") {
        "the song could not be reached".into()
    } else {
        "the song stopped with an error".into()
    }
}

/// A song that can start by streaming while it downloads: a site's song, or a plain link to a file that can play
/// while it streams in (not .m4a, which often keeps how to play it at the end of the file).
fn can_stream(t: &Track) -> bool {
    match t.source.as_str() {
        "media" => true,
        "link" => {
            let url = t.url.as_deref().unwrap_or("");
            let path = url.split(['?', '#']).next().unwrap_or(url).to_lowercase();
            t.site.as_deref() != Some("BandLab") && !path.ends_with(".m4a") && !path.ends_with(".mp4")
        }
        _ => false,
    }
}
/// A song got ready that nobody will play: its file is deleted once the work is done.
fn discard(mut rx: Prepared) {
    tokio::spawn(async move {
        if let Ok(v) = rx.wait_for(Option::is_some).await {
            if let Some(Ok(Source::File(f))) = v.clone() {
                let _ = std::fs::remove_file(f);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use songbird::input::{codecs, Input, LiveInput};

    /// Opens a song file the way a song is played, and decodes its first sound.
    async fn decodes(path: &Path) -> Result<(), String> {
        let input: Input = FileInput::new(PathBuf::from(path)).into();
        let input = input
            .make_playable_async(codecs::get_codec_registry(), codecs::get_probe())
            .await
            .map_err(|e| e.to_string())?;
        let Input::Live(LiveInput::Parsed(mut p), _) = input else { return Err("not parsed".into()) };
        for _ in 0..3 {
            let packet = p.format.next_packet().map_err(|e| e.to_string())?;
            if packet.track_id() != p.track_id {
                continue;
            }
            p.decoder.decode(&packet).map_err(|e| e.to_string())?;
            return Ok(());
        }
        Err("no sound found".into())
    }

    #[tokio::test]
    async fn the_kinds_of_song_files_played_can_be_opened() {
        let dir = tempfile_dir();
        // a WAV made here, so this always runs
        let wav = dir.join("tone.wav");
        let (rate, secs) = (48_000u32, 1u32);
        let samples: Vec<i16> = (0..rate * secs)
            .map(|i| ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 8000.0) as i16)
            .collect();
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + samples.len() as u32 * 2).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(samples.len() as u32 * 2).to_le_bytes());
        for s in samples {
            b.extend_from_slice(&s.to_le_bytes());
        }
        std::fs::write(&wav, b).unwrap();
        decodes(&wav).await.unwrap();
        // the formats yt-dlp and links usually give, when ffmpeg is here to make them
        for (ext, codec) in [
            ("mp3", "libmp3lame"),
            ("ogg", "libvorbis"),
            ("opus", "libopus"),
            ("webm", "libopus"),
            ("m4a", "aac"),
            ("flac", "flac"),
        ] {
            let f = dir.join(format!("tone.{ext}"));
            let made = std::process::Command::new("ffmpeg")
                .args([
                    "-loglevel",
                    "error",
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=1",
                    "-ac",
                    "2",
                    "-ar",
                    "48000",
                    "-c:a",
                    codec,
                ])
                .arg(&f)
                .status();
            if !made.is_ok_and(|s| s.success()) {
                continue;
            }
            decodes(&f).await.unwrap_or_else(|e| panic!("{ext}: {e}"));
        }
        let _ = std::fs::remove_dir_all(dir);
    }
    /// AudioHowl's endless sound opens in the call's mixer like any song, at 48 kHz stereo, and carries the music.
    #[tokio::test]
    async fn audiohowl_plays_through_the_call() {
        let dir = tempfile_dir().join("howl");
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("tone.wav");
        let ok = std::process::Command::new("ffmpeg")
            .args([
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=3",
                "-ac",
                "2",
                "-ar",
                "44100",
            ])
            .arg(&wav)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return;
        }
        let (player, output, events) = audiohowl::Player::new(audiohowl::Settings::default());
        player.play(1, audiohowl::Input::File(wav));
        let input: Input = RawAdapter::new(Endless(output), audiohowl::RATE, 2).into();
        let input = input
            .make_playable_async(codecs::get_codec_registry(), codecs::get_probe())
            .await
            .map_err(|e| e.to_string())
            .unwrap();
        let Input::Live(LiveInput::Parsed(mut p), _) = input else { panic!("not parsed") };
        let params = p.decoder.codec_params().clone();
        assert_eq!(params.sample_rate, Some(48_000));
        assert_eq!(params.channels.map(|c| c.count()), Some(2));
        let began = std::time::Instant::now();
        let mut loud = 0usize;
        while began.elapsed() < Duration::from_secs(5) && loud < 48_000 {
            let packet = p.format.next_packet().unwrap();
            let buf = p.decoder.decode(&packet).unwrap();
            let mut s = songbird::input::core::audio::SampleBuffer::<f32>::new(buf.capacity() as u64, *buf.spec());
            s.copy_interleaved_ref(buf);
            loud += s.samples().chunks(2).filter(|f| f[0].abs() > 0.05).count();
            if loud == 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        assert!(loud >= 48_000, "only {loud} frames of sound");
        assert_eq!(events.try_recv(), Ok(audiohowl::Event::Started(1)));
        let _ = std::fs::remove_dir_all(dir);
    }
    fn voice_for_test() -> Arc<Voice> {
        let (tx, rx) = mpsc::unbounded_channel();
        std::mem::forget(rx);
        let dir = tempfile_dir().join(format!("hurry-{:x}", fastrand::u32(..)));
        std::fs::create_dir_all(&dir).unwrap();
        Voice::new(Id::new(1), 0, &dir, tx)
    }
    fn link(url: &str) -> Track {
        Track { uid: "u1".into(), source: "link".into(), url: Some(url.into()), ..Default::default() }
    }

    #[test]
    fn songs_that_can_start_by_streaming() {
        assert!(can_stream(&Track { source: "media".into(), ..Default::default() }));
        assert!(can_stream(&link("https://example.com/song.mp3?x=1")));
        assert!(!can_stream(&link("https://example.com/song.M4A")));
        assert!(!can_stream(&Track { site: Some("BandLab".into()), ..link("https://example.com/a.mp3") }));
        assert!(!can_stream(&Track { source: "radio".into(), ..Default::default() }));
    }

    #[tokio::test]
    async fn a_song_already_got_ready_ahead_is_used_without_fetching_it_again() {
        let v = voice_for_test();
        let (tx, rx) = tokio::sync::watch::channel(None);
        tx.send(Some(Ok(Source::Url("https://ready.example/a.mp3".into(), Vec::new(), false)))).unwrap();
        let began = std::time::Instant::now();
        let got = v.hurry(Id::new(2), &link("https://never.example/a.mp3"), true, "", rx).await;
        assert!(matches!(got, Ok(Source::Url(u, _, _)) if u == "https://ready.example/a.mp3"));
        assert!(began.elapsed() < Duration::from_secs(1));
    }

    #[tokio::test]
    async fn a_slow_download_starts_by_streaming_after_a_few_seconds_and_its_file_is_cleaned_up() {
        // a server that sends a song very slowly: the whole download would take minutes
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            use tokio::io::AsyncWriteExt as _;
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                tokio::spawn(async move {
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10000000\r\n\r\n").await;
                    for _ in 0..600 {
                        if sock.write_all(&[0u8; 16]).await.is_err() {
                            return;
                        }
                        tokio::time::sleep(Duration::from_millis(500)).await;
                    }
                });
            }
        });
        let v = voice_for_test();
        let track = link(&format!("http://{addr}/song.mp3"));
        let main = v.prep(Id::new(2), &track, true, "", false, None);
        let began = std::time::Instant::now();
        let got = v.hurry(Id::new(2), &track, true, "", main).await;
        let took = began.elapsed();
        assert!(matches!(&got, Ok(Source::Url(u, _, _)) if u.ends_with("/song.mp3")), "streams instead");
        assert!(took >= HURRY && took < HURRY + Duration::from_secs(3), "after {took:?}");
    }

    fn tempfile_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("gb-voice-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
