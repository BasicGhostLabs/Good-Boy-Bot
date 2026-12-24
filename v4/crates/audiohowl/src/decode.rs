//! One song's decoder. It runs on its own thread and works ahead of what is playing, turning the file or stream
//! into 48 kHz stereo in 20 ms chunks. A slow disk, a slow network or a busy computer only delays this thread; what
//! is already decoded keeps playing.

use crate::dsp::Loudness;
use crate::{CHUNK, RATE};
use rubato::{FftFixedIn, Resampler};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CodecRegistry, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymErr;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream, ReadOnlySource};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

/// Where a song comes from.
pub enum Input {
    /// A file on disk (can be seeked both ways).
    File(PathBuf),
    /// Bytes as they arrive, such as a download in progress. `ext` helps tell the format ("webm", "mp3").
    /// Seeking forward works by skipping; seeking back doesn't.
    Stream { reader: Box<dyn Read + Send + Sync>, ext: Option<String> },
}

impl std::fmt::Debug for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Input::File(p) => write!(f, "File({})", p.display()),
            Input::Stream { ext, .. } => write!(f, "Stream({ext:?})"),
        }
    }
}

/// What the player and the decoder share about one song.
#[derive(Default)]
pub(crate) struct Ctl {
    pub stop: AtomicBool,
    pub done: AtomicBool,
    pub failed: Mutex<Option<String>>,
    /// A seek asked for (seconds), with its generation.
    pub seek: Mutex<Option<(f64, u64)>>,
    pub gen: AtomicU64,
    /// The song's length in seconds, when the file says it.
    pub length: Mutex<Option<f64>>,
    /// Pieces decoded and waiting.
    pub queued: std::sync::atomic::AtomicUsize,
}

/// A 20 ms piece of sound: its seek generation, the suggested loudness gain, and 960 stereo frames (fewer at the end).
pub(crate) struct Piece {
    pub gen: u64,
    pub level: f32,
    pub pcm: Vec<f32>,
}

/// The playing side of a song.
pub(crate) struct Feed {
    pub rx: Receiver<Piece>,
    pub ctl: Arc<Ctl>,
}

static REGISTRY: std::sync::OnceLock<CodecRegistry> = std::sync::OnceLock::new();
fn registry() -> &'static CodecRegistry {
    REGISTRY.get_or_init(|| {
        let mut r = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut r);
        r.register_all::<crate::opus::OpusDecoder>();
        r
    })
}

/// Starts decoding a song. `ahead`: how many 20 ms pieces may wait decoded (the buffer that covers a slow source).
pub(crate) fn start(input: Input, ahead: usize, target_lufs: f64, level: bool) -> Feed {
    let (tx, rx) = sync_channel(ahead.max(4));
    let ctl = Arc::new(Ctl::default());
    let c = ctl.clone();
    let spawned = std::thread::Builder::new().name("audiohowl-decode".into()).spawn(move || {
        if let Err(why) = run(input, &tx, &c, target_lufs, level) {
            *c.failed.lock().unwrap_or_else(|p| p.into_inner()) = Some(why);
        }
        c.done.store(true, Ordering::Release);
    });
    if spawned.is_err() {
        *ctl.failed.lock().unwrap_or_else(|p| p.into_inner()) = Some("the decoder could not start".into());
        ctl.done.store(true, Ordering::Release);
    }
    Feed { rx, ctl }
}

/// Sends a piece, waiting while the buffer is full. False when the song was stopped meanwhile.
fn send(tx: &SyncSender<Piece>, ctl: &Ctl, mut piece: Piece) -> bool {
    loop {
        if ctl.stop.load(Ordering::Acquire) {
            return false;
        }
        match tx.try_send(piece) {
            Ok(()) => {
                ctl.queued.fetch_add(1, Ordering::AcqRel);
                return true;
            }
            Err(TrySendError::Full(p)) => {
                // a seek doesn't wait behind a full buffer of the old position
                if ctl.seek.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
                    return true;
                }
                piece = p;
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(TrySendError::Disconnected(_)) => return false,
        }
    }
}

struct Out {
    buf: Vec<f32>,
    gen: u64,
}

fn run(input: Input, tx: &SyncSender<Piece>, ctl: &Ctl, target: f64, level: bool) -> Result<(), String> {
    let mut hint = Hint::new();
    let (source, seekable): (Box<dyn MediaSource>, bool) = match input {
        Input::File(path) => {
            if let Some(e) = path.extension().and_then(|e| e.to_str()) {
                hint.with_extension(e);
            }
            let f = std::fs::File::open(&path).map_err(|e| format!("the song file could not be opened ({e})"))?;
            (Box::new(f), true)
        }
        Input::Stream { reader, ext } => {
            if let Some(e) = &ext {
                hint.with_extension(e);
            }
            (Box::new(ReadOnlySource::new(reader)), false)
        }
    };
    let mss = MediaSourceStream::new(source, Default::default());
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
        .map_err(|e| format!("the song's format isn't one I can play ({e})"))?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or("the file has no sound in it")?
        .clone();
    let id = track.id;
    let mut decoder = registry()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("the song's sound isn't one I can play ({e})"))?;
    if let (Some(n), Some(tb)) = (track.codec_params.n_frames, track.codec_params.time_base) {
        let t = tb.calc_time(n);
        *ctl.length.lock().unwrap_or_else(|p| p.into_inner()) = Some(t.seconds as f64 + t.frac);
    }

    let mut rate = track.codec_params.sample_rate.unwrap_or(RATE);
    let mut resampler: Option<FftFixedIn<f32>> = None;
    let mut pending: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
    let mut out = Out { buf: Vec::with_capacity(CHUNK * 4), gen: 0 };
    let mut meter = Loudness::default();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    // a forward seek on a stream that can't seek: pieces are decoded and dropped until here (in frames)
    let mut skip_to: Option<(u64, u64)> = None;
    let mut decoded_frames: u64 = 0;

    // the first pieces wait until about 3 seconds have been measured (or 300 ms have passed), so the song starts at
    // the right loudness instead of sliding to it
    let began = std::time::Instant::now();
    let mut first = true;
    let emit = |out: &mut Out, meter: &Loudness, last: bool, first: &mut bool| -> bool {
        if *first && level && !last && meter.seconds() < 3.0 && began.elapsed() < Duration::from_millis(300) {
            return true;
        }
        *first = false;
        while out.buf.len() >= CHUNK * 2 || (last && !out.buf.is_empty()) {
            let n = (CHUNK * 2).min(out.buf.len());
            let pcm: Vec<f32> = out.buf.drain(..n).collect();
            let gain = if level { crate::dsp::level_gain(meter.lufs(), meter.seconds(), target) } else { 1.0 };
            if !send(tx, ctl, Piece { gen: out.gen, level: gain, pcm }) {
                return false;
            }
        }
        true
    };

    loop {
        if ctl.stop.load(Ordering::Acquire) {
            return Ok(());
        }
        // a seek: jump there, forget what was decoded for the old place
        if let Some((secs, gen)) = ctl.seek.lock().unwrap_or_else(|p| p.into_inner()).take() {
            out.buf.clear();
            pending[0].clear();
            pending[1].clear();
            if let Some(r) = resampler.as_mut() {
                r.reset();
            }
            out.gen = gen;
            let target_frame = (secs.max(0.0) * f64::from(RATE)) as u64;
            if seekable {
                let to = SeekTo::Time { time: Time::from(secs.max(0.0)), track_id: Some(id) };
                match format.seek(SeekMode::Accurate, to) {
                    Ok(_) => {
                        decoder.reset();
                        decoded_frames = target_frame;
                    }
                    Err(_) => skip_to = Some((target_frame, gen)),
                }
            } else if target_frame > decoded_frames {
                skip_to = Some((target_frame, gen));
            }
            // a stream can't go back: it carries on from where it is
        }
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymErr::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymErr::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => {
                // the end of a stream that stopped early still plays what arrived
                if decoded_frames > 0 {
                    break;
                }
                return Err(format!("the song could not be read ({e})"));
            }
        };
        if packet.track_id() != id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            // one damaged packet is skipped, as a player does
            Err(SymErr::DecodeError(_)) => continue,
            Err(e) => return Err(format!("the song could not be decoded ({e})")),
        };
        let spec = *decoded.spec();
        if spec.rate != rate || (resampler.is_none() && spec.rate != RATE) {
            rate = spec.rate;
            resampler = if rate == RATE {
                None
            } else {
                Some(
                    FftFixedIn::<f32>::new(rate as usize, RATE as usize, 1024, 2, 2)
                        .map_err(|e| format!("the song's sample rate can't be changed ({e})"))?,
                )
            };
        }
        let need = decoded.capacity() as u64;
        let sb = match &mut sample_buf {
            Some(b) if b.capacity() as u64 >= need * spec.channels.count() as u64 => b,
            slot => slot.insert(SampleBuffer::<f32>::new(need, spec)),
        };
        sb.copy_interleaved_ref(decoded);
        let chans = spec.channels.count().max(1);
        let frames = sb.samples().len() / chans;
        // to stereo: mono is copied to both sides, more channels keep front left and right
        for f in sb.samples().chunks_exact(chans) {
            let (l, r) = if chans == 1 { (f[0], f[0]) } else { (f[0], f[1]) };
            pending[0].push(l);
            pending[1].push(r);
        }
        let mut stereo: Vec<f32> = Vec::new();
        match resampler.as_mut() {
            None => {
                for (left, right) in pending[0].iter().zip(&pending[1]) {
                    stereo.extend([*left, *right]);
                }
                pending[0].clear();
                pending[1].clear();
            }
            Some(r) => {
                while pending[0].len() >= r.input_frames_next() {
                    let n = r.input_frames_next();
                    let chunk = [&pending[0][..n], &pending[1][..n]];
                    let res = r.process(&chunk, None).map_err(|e| format!("resampling failed ({e})"))?;
                    for (left, right) in res[0].iter().zip(&res[1]) {
                        stereo.extend([*left, *right]);
                    }
                    pending[0].drain(..n);
                    pending[1].drain(..n);
                }
            }
        }
        let made = (stereo.len() / 2) as u64;
        let before = decoded_frames;
        decoded_frames += if resampler.is_some() { made } else { frames as u64 };
        if let Some((to, gen)) = skip_to {
            if gen != out.gen {
                skip_to = None;
            } else if decoded_frames <= to {
                continue;
            } else {
                let drop = ((to.saturating_sub(before)) as usize * 2).min(stereo.len());
                stereo.drain(..drop);
                skip_to = None;
            }
        }
        if level {
            meter.feed(&stereo);
        }
        out.buf.extend_from_slice(&stereo);
        if !emit(&mut out, &meter, false, &mut first) {
            return Ok(());
        }
    }
    // the end: what the resampler still holds, then the last short piece
    if let Some(r) = resampler.as_mut() {
        if !pending[0].is_empty() {
            let chunk = [&pending[0][..], &pending[1][..]];
            if let Ok(res) = r.process_partial(Some(&chunk), None) {
                for (left, right) in res[0].iter().zip(&res[1]) {
                    out.buf.extend([*left, *right]);
                }
            }
        }
    }
    emit(&mut out, &meter, true, &mut first);
    Ok(())
}
