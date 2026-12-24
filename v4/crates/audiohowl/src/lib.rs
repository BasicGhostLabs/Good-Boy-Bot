//! # AudioHowl
//!
//! A steady, high-quality audio engine. It plays one song after another as 48 kHz stereo, and gives the sound out
//! in 20 ms pieces to whatever sends it on (a Discord voice connection, a speaker, a recording).
//!
//! What makes it steady: every song is decoded on its own thread, ahead of what is playing (15 seconds by
//! default). Reading the sound never waits for anything: not a disk, not the network, not a lock held for long. So
//! a slow download, a network drop of up to the buffer's length, or a busy computer can't be heard. If the buffer
//! ever does run dry, the gap is filled with silence and counted, so problems can be measured instead of guessed.
//! Nothing grows while it plays: the buffers are fixed, so hour 24 sounds and costs the same as minute 1.
//!
//! What makes it sound good: every song is brought to the same loudness (ITU-R BS.1770 measurement, -14 LUFS by
//! default, like the big streaming services), a limiter keeps peaks from ever clipping, songs can crossfade, and
//! there are EQ presets. Volume changes, pauses, skips and seeks are smoothed so they never click.
//!
//! ```no_run
//! use audiohowl::{Player, Input};
//! let (player, mut output, events) = Player::new(Default::default());
//! player.play(1, Input::File("song.mp3".into()));
//! let mut piece = [0f32; audiohowl::CHUNK * 2];
//! output.read(&mut piece); // call every 20 ms; it never blocks
//! # let _ = events;
//! ```

mod decode;
pub mod dsp;
mod opus;

pub use decode::Input;
pub use dsp::Eq;

use decode::{Feed, Piece};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};

/// Samples per second, per channel.
pub const RATE: u32 = 48_000;
/// Frames in one 20 ms piece.
pub const CHUNK: usize = 960;
/// A click-free fade for stops, skips and seeks (frames).
const QUICK_FADE: usize = 1_440; // 30 ms

/// How the player behaves. All of these can be changed while it plays.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Seconds of each song decoded ahead of what is playing.
    pub ahead_secs: f32,
    /// Seconds two songs overlap when one follows another (0: none).
    pub crossfade_secs: f32,
    /// Bring every song to the same loudness.
    pub even_loudness: bool,
    /// The loudness songs are brought to.
    pub target_lufs: f64,
    pub eq: Eq,
    /// 0.0 to 2.0 (1.0 is unchanged).
    pub volume: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            ahead_secs: 15.0,
            crossfade_secs: 0.0,
            even_loudness: true,
            target_lufs: -14.0,
            eq: Eq::Flat,
            volume: 1.0,
        }
    }
}

/// What happened, for whoever runs the player.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The song's first sound went out.
    Started(u64),
    /// The song ended: it finished, or it was stopped or replaced.
    Ended(u64),
    /// The song couldn't be played.
    Failed(u64, String),
}

/// Numbers for checking how playback is going.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stats {
    /// 20 ms pieces given out.
    pub pieces: u64,
    /// Pieces that had to be silence because a playing song's buffer was empty (a gap someone could hear).
    pub gaps: u64,
    /// Seconds of the current song decoded and waiting.
    pub buffered_secs: f32,
    /// Where the current song is, in seconds.
    pub position_secs: f64,
    /// The current song has been decoded to its end (what's left is all buffered).
    pub decoded_all: bool,
}

struct Song {
    id: u64,
    feed: Feed,
    started: bool,
    /// The seek generation pieces must match.
    gen: u64,
    /// Frames given out since the last seek, and where that seek went.
    played: u64,
    base: f64,
    piece: Option<Piece>,
    at: usize,
    level: f32,
}

impl Song {
    fn new(id: u64, feed: Feed) -> Song {
        Song { id, feed, started: false, gen: 0, played: 0, base: 0.0, piece: None, at: 0, level: 1.0 }
    }
    fn position(&self) -> f64 {
        self.base + self.played as f64 / f64::from(RATE)
    }
    fn length(&self) -> Option<f64> {
        *self.feed.ctl.length.lock().unwrap_or_else(|p| p.into_inner())
    }
    /// Takes up to `want` frames into `out` (added in, times `gain`). Gives how many frames it had, and whether it
    /// has ended (decoded to the end and all given out).
    fn take(&mut self, out: &mut [f32], gain_from: f32, gain_to: f32, even: bool) -> (usize, bool) {
        let want = out.len() / 2;
        let mut got = 0;
        while got < want {
            if self.piece.as_ref().is_none_or(|p| self.at >= p.pcm.len()) {
                match self.feed.rx.try_recv() {
                    Ok(p) => {
                        self.feed.ctl.queued.fetch_sub(1, Ordering::AcqRel);
                        if p.gen != self.gen {
                            continue;
                        }
                        if !self.started && self.played == 0 && self.piece.is_none() {
                            // the first piece sets the level outright; after that it only moves slowly
                            self.level = if even { p.level } else { 1.0 };
                        }
                        self.piece = Some(p);
                        self.at = 0;
                    }
                    Err(TryRecvError::Empty) => {
                        let done = self.feed.ctl.done.load(Ordering::Acquire);
                        // nothing more will come once the decoder has finished and its pieces are all read
                        return (got, done && self.feed.rx.try_recv().is_err());
                    }
                    Err(TryRecvError::Disconnected) => return (got, true),
                }
            }
            let Some(p) = self.piece.as_ref() else { break };
            let n = ((p.pcm.len() - self.at) / 2).min(want - got);
            let target = if even { p.level } else { 1.0 };
            for i in 0..n {
                // loudness moves slowly (about 2 seconds), so it is never heard as pumping
                self.level += (target - self.level) * 0.000_01;
                let t = (got + i) as f32 / want.max(1) as f32;
                let g = self.level * (gain_from + (gain_to - gain_from) * t);
                out[(got + i) * 2] += p.pcm[self.at + i * 2] * g;
                out[(got + i) * 2 + 1] += p.pcm[self.at + i * 2 + 1] * g;
            }
            self.at += n * 2;
            got += n;
            self.played += n as u64;
        }
        (got, false)
    }
}

/// A song on its way out: it plays on, getting quieter, for `left` more frames.
struct Fading {
    song: Song,
    left: usize,
    total: usize,
}

struct State {
    settings: Settings,
    now: Option<Song>,
    next: Option<Song>,
    fading: Vec<Fading>,
    /// A song that faded in over a crossfade: frames left and total.
    fade_in: Option<(usize, usize)>,
    paused: bool,
    volume_now: f32,
    filters: Vec<dsp::Biquad>,
    limiter: dsp::Limiter,
    stats: Stats,
    events: Sender<Event>,
}

/// Controls the player. Cheap to clone; every call returns at once.
#[derive(Clone)]
pub struct Player {
    state: Arc<Mutex<State>>,
}

/// Where the sound comes out. There is one; read it every 20 ms (or as fast as you like, for a file).
pub struct Output {
    state: Arc<Mutex<State>>,
    mix: Vec<f32>,
    bytes: Vec<u8>,
    bytes_at: usize,
}

impl Player {
    /// A new player, its output, and where its events arrive.
    pub fn new(settings: Settings) -> (Player, Output, Receiver<Event>) {
        let (tx, rx) = channel();
        let filters = settings.eq.filters();
        let volume_now = settings.volume;
        let state = Arc::new(Mutex::new(State {
            settings,
            now: None,
            next: None,
            fading: Vec::new(),
            fade_in: None,
            paused: false,
            volume_now,
            filters,
            limiter: dsp::Limiter::default(),
            stats: Stats::default(),
            events: tx,
        }));
        (
            Player { state: state.clone() },
            Output { state, mix: vec![0.0; CHUNK * 2], bytes: Vec::new(), bytes_at: 0 },
            rx,
        )
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }
    fn feed(&self, input: Input) -> Feed {
        let s = self.lock().settings.clone();
        let ahead = (s.ahead_secs.max(1.0) * 50.0) as usize;
        decode::start(input, ahead, s.target_lufs, s.even_loudness)
    }
    /// Plays a song now. What was playing fades out (over the crossfade, or 30 ms).
    pub fn play(&self, id: u64, input: Input) {
        let feed = self.feed(input);
        let mut s = self.lock();
        start(&mut s, Song::new(id, feed));
    }
    /// Plays the song got ready with `preload` now (a skip to it), so it starts at once. False when none is ready.
    pub fn advance(&self) -> bool {
        let mut s = self.lock();
        match s.next.take() {
            Some(next) => {
                start(&mut s, next);
                true
            }
            None => false,
        }
    }
    /// Forgets the song got ready with `preload`.
    pub fn forget_next(&self) {
        if let Some(n) = self.lock().next.take() {
            n.feed.ctl.stop.store(true, Ordering::Release);
        }
    }
    /// The song got ready to play next, if there is one.
    pub fn next_id(&self) -> Option<u64> {
        self.lock().next.as_ref().map(|n| n.id)
    }
    /// Gets the song after this one ready, so it starts with no gap (or crossfades in).
    pub fn preload(&self, id: u64, input: Input) {
        let feed = self.feed(input);
        let mut s = self.lock();
        if let Some(old) = s.next.replace(Song::new(id, feed)) {
            old.feed.ctl.stop.store(true, Ordering::Release);
        }
    }
    /// Stops the song (and forgets the next one).
    pub fn stop(&self) {
        let mut s = self.lock();
        if let Some(old) = s.now.take() {
            let _ = s.events.send(Event::Ended(old.id));
            s.fading.push(Fading { song: old, left: QUICK_FADE, total: QUICK_FADE });
        }
        if let Some(n) = s.next.take() {
            n.feed.ctl.stop.store(true, Ordering::Release);
        }
        s.fade_in = None;
    }
    pub fn pause(&self, paused: bool) {
        self.lock().paused = paused;
    }
    /// 0.0 to 2.0. The change is smoothed.
    pub fn volume(&self, v: f32) {
        self.lock().settings.volume = v.clamp(0.0, 2.0);
    }
    pub fn eq(&self, eq: Eq) {
        let mut s = self.lock();
        s.settings.eq = eq;
        s.filters = eq.filters();
    }
    pub fn crossfade(&self, secs: f32) {
        self.lock().settings.crossfade_secs = secs.clamp(0.0, 12.0);
    }
    /// Even loudness on or off (for songs started from now on; the current one keeps its level).
    pub fn even_loudness(&self, on: bool) {
        self.lock().settings.even_loudness = on;
    }
    /// Jumps within the current song. False when there is no song.
    pub fn seek(&self, secs: f64) -> bool {
        let mut s = self.lock();
        let Some(song) = s.now.as_mut() else { return false };
        let gen = song.gen + 1;
        song.gen = gen;
        song.base = secs.max(0.0);
        song.played = 0;
        song.piece = None;
        song.at = 0;
        song.feed.ctl.gen.store(gen, Ordering::Release);
        *song.feed.ctl.seek.lock().unwrap_or_else(|p| p.into_inner()) = Some((secs.max(0.0), gen));
        true
    }
    /// The current song and where it is (seconds).
    pub fn position(&self) -> Option<(u64, f64)> {
        self.lock().now.as_ref().map(|s| (s.id, s.position()))
    }
    pub fn stats(&self) -> Stats {
        let s = self.lock();
        let mut st = s.stats;
        st.buffered_secs =
            s.now.as_ref().map(|n| n.feed.ctl.queued.load(Ordering::Acquire) as f32 * 0.02).unwrap_or(0.0);
        st.decoded_all = s.now.as_ref().is_none_or(|n| n.feed.ctl.done.load(Ordering::Acquire));
        st
    }
    /// Whether anything is playing or about to.
    pub fn busy(&self) -> bool {
        let s = self.lock();
        s.now.is_some() || !s.fading.is_empty()
    }
}

impl Output {
    /// Fills `out` (stereo, interleaved) with the next sound. Never blocks; silence when nothing plays.
    pub fn read(&mut self, out: &mut [f32]) {
        for block in out.chunks_mut(CHUNK * 2) {
            self.mix.clear();
            self.mix.resize(block.len(), 0.0);
            let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
            mix_block(&mut s, &mut self.mix);
            drop(s);
            block.copy_from_slice(&self.mix);
        }
    }
    /// The same sound as little-endian f32 bytes, for something that reads a byte stream (always fills `buf`).
    pub fn read_bytes(&mut self, buf: &mut [u8]) -> usize {
        let mut done = 0;
        while done < buf.len() {
            if self.bytes_at >= self.bytes.len() {
                let mut block = vec![0f32; CHUNK * 2];
                self.read(&mut block);
                self.bytes.clear();
                for v in block {
                    self.bytes.extend_from_slice(&v.to_le_bytes());
                }
                self.bytes_at = 0;
            }
            let n = (self.bytes.len() - self.bytes_at).min(buf.len() - done);
            buf[done..done + n].copy_from_slice(&self.bytes[self.bytes_at..self.bytes_at + n]);
            self.bytes_at += n;
            done += n;
        }
        done
    }
}

impl std::io::Read for Output {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        Ok(self.read_bytes(buf))
    }
}

/// What was playing fades out (over the crossfade, or 30 ms) and `song` starts.
fn start(s: &mut State, song: Song) {
    let cross = (s.settings.crossfade_secs * RATE as f32) as usize;
    let fade = if cross > 0 { cross } else { QUICK_FADE };
    if let Some(old) = s.now.take() {
        let _ = s.events.send(Event::Ended(old.id));
        s.fading.push(Fading { song: old, left: fade, total: fade });
    }
    s.fade_in = (cross > 0 && !s.fading.is_empty()).then_some((cross, cross));
    s.now = Some(song);
    s.paused = false;
}

fn mix_block(s: &mut State, mix: &mut [f32]) {
    s.stats.pieces += 1;
    if s.paused {
        // nothing is used up while paused, so it picks up exactly where it stopped
        return;
    }
    let frames = mix.len() / 2;
    let even = s.settings.even_loudness;
    // songs on their way out
    let mut i = 0;
    while i < s.fading.len() {
        let f = &mut s.fading[i];
        let n = frames.min(f.left);
        let from = f.left as f32 / f.total as f32;
        let to = (f.left - n) as f32 / f.total as f32;
        let (got, ended) = f.song.take(&mut mix[..n * 2], from, to, even);
        f.left -= n;
        if f.left == 0 || ended || got < n {
            let gone = s.fading.remove(i);
            gone.song.feed.ctl.stop.store(true, Ordering::Release);
        } else {
            i += 1;
        }
    }
    // the song itself
    let cross = (s.settings.crossfade_secs * RATE as f32) as usize;
    if let Some(song) = s.now.as_mut() {
        let (from, to) = match s.fade_in.as_mut() {
            Some((left, total)) => {
                let n = frames.min(*left);
                let a = 1.0 - *left as f32 / *total as f32;
                *left -= n;
                let b = 1.0 - *left as f32 / *total as f32;
                (a, b)
            }
            None => (1.0, 1.0),
        };
        if s.fade_in.is_some_and(|(l, _)| l == 0) {
            s.fade_in = None;
        }
        let (got, ended) = song.take(mix, from, to, even);
        if got > 0 && !song.started {
            song.started = true;
            let _ = s.events.send(Event::Started(song.id));
        }
        if got < frames && !ended && song.started {
            s.stats.gaps += 1;
        }
        let waiting = song.feed.ctl.queued.load(Ordering::Acquire);
        s.stats.buffered_secs = waiting as f32 * 0.02;
        let song = s.now.as_mut().expect("still here");
        let failed = song.feed.ctl.failed.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let id = song.id;
        let position = song.position();
        let length = song.length();
        if ended {
            let done = s.now.take();
            match failed {
                Some(why) if done.as_ref().is_some_and(|d| !d.started) => {
                    let _ = s.events.send(Event::Failed(id, why));
                }
                _ => {
                    let _ = s.events.send(Event::Ended(id));
                }
            }
            // the next song, ready and waiting, starts straight away and fills the rest of this piece: no gap
            s.now = s.next.take();
            s.fade_in = None;
            if let Some(next) = s.now.as_mut() {
                let (more, _) = next.take(&mut mix[got * 2..], 1.0, 1.0, even);
                if more > 0 && !next.started {
                    next.started = true;
                    let _ = s.events.send(Event::Started(next.id));
                }
            }
        } else if cross > 0
            && s.next.is_some()
            && length.is_some_and(|l| l - position <= cross as f64 / f64::from(RATE))
        {
            // crossfade: the next song starts while this one fades out over what is left of it
            let left = ((length.unwrap_or(0.0) - position).max(0.0) * f64::from(RATE)) as usize;
            if let (Some(old), Some(new)) = (s.now.take(), s.next.take()) {
                let _ = s.events.send(Event::Ended(old.id));
                s.fading.push(Fading { song: old, left: left.max(1), total: left.max(1) });
                s.now = Some(new);
                s.fade_in = Some((left.max(1), left.max(1)));
            }
        }
    }
    if let Some(song) = s.now.as_ref() {
        s.stats.position_secs = song.position();
    }
    // the sound's shape, volume and the limiter
    for f in s.filters.iter_mut() {
        f.process(mix);
    }
    let target = s.settings.volume;
    for fr in mix.chunks_exact_mut(2) {
        s.volume_now += (target - s.volume_now) * 0.002;
        fr[0] *= s.volume_now;
        fr[1] *= s.volume_now;
    }
    s.limiter.process(mix);
}
