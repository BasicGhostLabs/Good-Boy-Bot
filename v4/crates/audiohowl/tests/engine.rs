//! AudioHowl's promises, measured: songs start fast, play to the end with no gaps, follow each other with no gap
//! (or crossfade), sound equally loud, survive a source that stalls, and nothing grows over a long run.

use audiohowl::{Event, Input, Player, Settings, CHUNK, RATE};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Memory and timing are measured for the whole test program, so the tests take turns.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
fn alone() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner())
}

/// A 16-bit stereo WAV file of a tone.
fn tone(dir: &Path, name: &str, freq: f32, amp: f32, secs: f32, rate: u32) -> PathBuf {
    let frames = (rate as f32 * secs) as u32;
    let mut data = Vec::with_capacity(frames as usize * 4);
    for i in 0..frames {
        let v = (amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin() * 32767.0) as i16;
        data.extend_from_slice(&v.to_le_bytes());
        data.extend_from_slice(&v.to_le_bytes());
    }
    let mut f = Vec::new();
    f.extend_from_slice(b"RIFF");
    f.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    f.extend_from_slice(b"WAVEfmt ");
    f.extend_from_slice(&16u32.to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&2u16.to_le_bytes());
    f.extend_from_slice(&rate.to_le_bytes());
    f.extend_from_slice(&(rate * 4).to_le_bytes());
    f.extend_from_slice(&4u16.to_le_bytes());
    f.extend_from_slice(&16u16.to_le_bytes());
    f.extend_from_slice(b"data");
    f.extend_from_slice(&(data.len() as u32).to_le_bytes());
    f.extend_from_slice(&data);
    let path = dir.join(name);
    std::fs::write(&path, f).unwrap();
    path
}
fn dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("audiohowl-test-{}-{}", std::process::id(), fastrand()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn fastrand() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64
}
fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}
/// Reads pieces until `until` says stop, waiting for the decoder when it is still busy getting ready (a test reads
/// far faster than real time). Gives every piece read.
fn piece(out: &mut audiohowl::Output) -> Vec<f32> {
    let mut p = vec![0f32; CHUNK * 2];
    out.read(&mut p);
    p
}
fn wait_ready(player: &Player) {
    let began = Instant::now();
    while player.stats().buffered_secs < 0.5 && began.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(2));
    }
}
fn drain(events: &Receiver<Event>) -> Vec<Event> {
    events.try_iter().collect()
}

#[test]
fn a_song_plays_to_the_end_with_no_gaps() {
    let _alone = alone();
    let d = dir();
    let song = tone(&d, "a.wav", 440.0, 0.3, 5.0, 48_000);
    let (player, mut out, events) = Player::new(Settings { even_loudness: false, ..Default::default() });
    player.play(1, Input::File(song));
    wait_ready(&player);
    let mut sound = 0;
    for _ in 0..400 {
        let p = piece(&mut out);
        if rms(&p) > 0.01 {
            sound += 1;
        }
        // keep ahead of the decoder in this fast test, as real time would
        if player.stats().buffered_secs < 0.2 && player.busy() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    assert!((248..=251).contains(&sound), "5 seconds is 250 pieces, got {sound}");
    let ev = drain(&events);
    assert_eq!(ev, vec![Event::Started(1), Event::Ended(1)]);
    assert_eq!(player.stats().gaps, 0);
    assert!(!player.busy());
}

#[test]
fn songs_at_other_rates_come_out_at_48khz_and_the_right_length() {
    let _alone = alone();
    let d = dir();
    let song = tone(&d, "b.wav", 440.0, 0.3, 4.0, 44_100);
    let (player, mut out, events) = Player::new(Settings { even_loudness: false, ..Default::default() });
    player.play(7, Input::File(song));
    wait_ready(&player);
    let mut frames = 0usize;
    loop {
        let p = piece(&mut out);
        frames += p.chunks_exact(2).filter(|f| f[0].abs() > 1e-4).count();
        if !player.busy() {
            break;
        }
        if player.stats().buffered_secs < 0.2 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let secs = frames as f32 / RATE as f32;
    assert!((secs - 4.0).abs() < 0.05, "{secs}");
    assert!(drain(&events).contains(&Event::Ended(7)));
}

#[test]
fn the_next_song_follows_with_no_gap() {
    let _alone = alone();
    let d = dir();
    let a = tone(&d, "a.wav", 300.0, 0.3, 2.0, 48_000);
    let b = tone(&d, "b.wav", 600.0, 0.3, 2.0, 48_000);
    let (player, mut out, events) = Player::new(Settings { even_loudness: false, ..Default::default() });
    player.play(1, Input::File(a));
    player.preload(2, Input::File(b));
    wait_ready(&player);
    std::thread::sleep(Duration::from_millis(50));
    let mut quiet_in_middle = 0;
    let mut seen_sound = false;
    for _ in 0..230 {
        let p = piece(&mut out);
        let loud = rms(&p) > 0.05;
        if loud {
            seen_sound = true;
        } else if seen_sound && player.busy() {
            quiet_in_middle += 1;
        }
    }
    assert_eq!(quiet_in_middle, 0, "no silent piece between the songs");
    let ev = drain(&events);
    assert_eq!(ev, vec![Event::Started(1), Event::Ended(1), Event::Started(2), Event::Ended(2)], "{ev:?}");
}

#[test]
fn songs_crossfade_when_asked() {
    let _alone = alone();
    let d = dir();
    let a = tone(&d, "a.wav", 300.0, 0.3, 4.0, 48_000);
    let b = tone(&d, "b.wav", 600.0, 0.3, 4.0, 48_000);
    let (player, mut out, events) =
        Player::new(Settings { even_loudness: false, crossfade_secs: 2.0, ..Default::default() });
    player.play(1, Input::File(a));
    player.preload(2, Input::File(b));
    wait_ready(&player);
    std::thread::sleep(Duration::from_millis(50));
    let mut pieces = 0;
    while player.busy() && pieces < 1000 {
        piece(&mut out);
        pieces += 1;
        if pieces == 150 {
            // 3 seconds in: the second song has started under the first
            assert_eq!(player.position().map(|p| p.0), Some(2));
        }
    }
    // 4 + 4 seconds with 2 overlapping: about 6 seconds of sound
    assert!((295..=310).contains(&pieces), "{pieces}");
    let ev = drain(&events);
    assert!(ev.contains(&Event::Started(2)) && ev.contains(&Event::Ended(2)), "{ev:?}");
}

#[test]
fn quiet_and_loud_songs_come_out_equally_loud() {
    let _alone = alone();
    let d = dir();
    // about -22 and -6 LUFS: an old quiet recording and a loud modern one
    let quiet = tone(&d, "q.wav", 500.0, 0.08, 12.0, 48_000);
    let loud = tone(&d, "l.wav", 500.0, 0.6, 12.0, 48_000);
    let level = |path: PathBuf| {
        let (player, mut out, _e) = Player::new(Settings::default());
        player.play(1, Input::File(path));
        wait_ready(&player);
        std::thread::sleep(Duration::from_millis(100));
        let mut all = Vec::new();
        for i in 0..500 {
            let p = piece(&mut out);
            if i > 250 {
                all.extend(p);
            }
            if player.stats().buffered_secs < 0.2 {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        20.0 * rms(&all).log10()
    };
    let (q, l) = (level(quiet), level(loud));
    assert!((q - l).abs() < 1.5, "quiet {q:.1} dB, loud {l:.1} dB");
}

#[test]
fn seeking_jumps_within_the_song() {
    let _alone = alone();
    let d = dir();
    let song = tone(&d, "s.wav", 440.0, 0.3, 30.0, 48_000);
    let (player, mut out, events) = Player::new(Settings { even_loudness: false, ..Default::default() });
    player.play(1, Input::File(song));
    wait_ready(&player);
    for _ in 0..50 {
        piece(&mut out);
    }
    assert!(player.seek(25.0));
    let began = Instant::now();
    let mut pieces = 0;
    while player.busy() && began.elapsed() < Duration::from_secs(10) {
        piece(&mut out);
        pieces += 1;
        if player.stats().buffered_secs < 0.2 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    // 5 seconds were left after the seek
    assert!((240..=270).contains(&pieces), "{pieces}");
    assert!(drain(&events).contains(&Event::Ended(1)));
}

#[test]
fn a_broken_file_says_why() {
    let _alone = alone();
    let d = dir();
    let bad = d.join("bad.mp3");
    std::fs::write(&bad, b"this is not a song at all").unwrap();
    let (player, mut out, events) = Player::new(Settings::default());
    player.play(3, Input::File(bad));
    let began = Instant::now();
    let mut got = Vec::new();
    while got.is_empty() && began.elapsed() < Duration::from_secs(5) {
        piece(&mut out);
        got = drain(&events);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(matches!(&got[..], [Event::Failed(3, why)] if !why.is_empty()), "{got:?}");
}

#[test]
fn a_song_starts_within_a_fraction_of_a_second() {
    let _alone = alone();
    let d = dir();
    let song = tone(&d, "f.wav", 440.0, 0.3, 120.0, 44_100);
    let (player, mut out, events) = Player::new(Settings::default());
    let began = Instant::now();
    player.play(1, Input::File(song));
    // read in real time, as a voice connection does
    while !drain(&events).contains(&Event::Started(1)) {
        piece(&mut out);
        std::thread::sleep(Duration::from_millis(20));
        assert!(began.elapsed() < Duration::from_secs(2));
    }
    let took = began.elapsed();
    assert!(took < Duration::from_millis(500), "{took:?}");
}

/// A stream that sends `before` bytes, then nothing for `stall`, then the rest: like a network drop.
struct Stalling {
    data: Vec<u8>,
    at: usize,
    before: usize,
    stall: Duration,
    stalled: bool,
}
impl Read for Stalling {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.at >= self.before && !self.stalled {
            std::thread::sleep(self.stall);
            self.stalled = true;
        }
        let end = if self.stalled { self.data.len() } else { self.before };
        let n = (end - self.at).min(buf.len()).min(64 * 1024);
        buf[..n].copy_from_slice(&self.data[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// A 10-second network drop during a stream can't be heard. Takes about 25 seconds (it plays in real time).
#[test]
#[ignore = "runs in real time (about 25 seconds): cargo test -p audiohowl -- --ignored"]
fn a_ten_second_drop_in_the_source_is_not_heard() {
    let _alone = alone();
    let d = dir();
    let song = tone(&d, "stream.wav", 440.0, 0.3, 30.0, 48_000);
    let data = std::fs::read(&song).unwrap();
    // the drop comes 12 seconds into the song
    let before = 44 + 12 * 48_000 * 4;
    let reader = Stalling { data, at: 0, before, stall: Duration::from_secs(10), stalled: false };
    let (player, mut out, events) =
        Player::new(Settings { even_loudness: false, ahead_secs: 15.0, ..Default::default() });
    player.play(1, Input::Stream { reader: Box::new(reader), ext: Some("wav".into()) });
    let start = Instant::now();
    let mut next = start;
    let mut n = 0u64;
    while n < 50 * 24 {
        piece(&mut out);
        n += 1;
        next += Duration::from_millis(20);
        if let Some(wait) = next.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
    }
    assert_eq!(player.stats().gaps, 0, "{:?}", player.stats());
    assert!(drain(&events).contains(&Event::Started(1)));
}

/// Memory use in kilobytes and threads, from Linux's own numbers.
fn process() -> (u64, u64) {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let get = |k: &str| {
        s.lines()
            .find(|l| l.starts_with(k))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    };
    (get("VmRSS:"), get("Threads:"))
}

fn long_run(hours: f64) {
    let d = dir();
    let songs: Vec<PathBuf> = (0..4)
        .map(|i| {
            tone(
                &d,
                &format!("{i}.wav"),
                220.0 * (i + 1) as f32,
                0.05 + 0.1 * i as f32,
                180.0,
                if i % 2 == 0 { 48_000 } else { 44_100 },
            )
        })
        .collect();
    let (player, mut out, events) = Player::new(Settings { crossfade_secs: 3.0, ..Default::default() });
    let total = (hours * 3600.0 * 50.0) as u64;
    let mut id = 0u64;
    let next_song = |id: &mut u64| {
        *id += 1;
        Input::File(songs[(*id as usize) % songs.len()].clone())
    };
    player.play(1, next_song(&mut id));
    player.preload(2, next_song(&mut id));
    let mut first_hour_level = 0.0f64;
    let mut last_hour_level = 0.0f64;
    let mut cost_first = Duration::ZERO;
    let mut cost_last = Duration::ZERO;
    let hour = 3600 * 50;
    let mut mem_start = (0, 0);
    let warm = (hour / 4).min(total / 4);
    let mut p = vec![0f32; CHUNK * 2];
    for n in 0..total {
        // the starting point is taken once every kind of song has played and crossfaded a few times
        if n == warm {
            mem_start = process();
        }
        let t = Instant::now();
        out.read(&mut p);
        let spent = t.elapsed();
        let level: f64 = p.iter().map(|x| f64::from(*x) * f64::from(*x)).sum();
        if n < hour.min(total / 4) {
            first_hour_level += level;
            cost_first += spent;
        }
        if n >= total - hour.min(total / 4) {
            last_hour_level += level;
            cost_last += spent;
        }
        for e in events.try_iter() {
            if matches!(e, Event::Started(_)) {
                player.preload(id + 1, next_song(&mut id));
            }
        }
        // the test reads far faster than real time; it waits for the decoders only when they are behind
        while player.stats().buffered_secs < 1.0 && !player.stats().decoded_all {
            std::thread::sleep(Duration::from_micros(200));
        }
    }
    let mem_end = process();
    let stats = player.stats();
    assert_eq!(stats.gaps, 0, "{stats:?}");
    // the same sound at the end as at the start (within 1 dB)
    let db = 10.0 * (last_hour_level / first_hour_level).log10();
    assert!(db.abs() < 1.0, "level moved {db:.2} dB");
    // nothing grows: memory within 20 MB, the same threads
    assert!(mem_end.0 < mem_start.0 + 20_000, "memory {} kB -> {} kB", mem_start.0, mem_end.0);
    assert!(mem_end.1 <= mem_start.1 + 1, "threads {} -> {}", mem_start.1, mem_end.1);
    // reading costs the same at the end as at the start
    assert!(cost_last < cost_first * 2 + Duration::from_millis(50), "{cost_first:?} -> {cost_last:?}");
    eprintln!("{hours} h: {} pieces, {} songs, memory {} -> {} kB, threads {} -> {}, read cost first {cost_first:?} last {cost_last:?}", stats.pieces, id, mem_start.0, mem_end.0, mem_start.1, mem_end.1);
}

#[test]
fn one_hour_nonstop_stays_the_same() {
    let _alone = alone();
    long_run(1.0);
}

/// 24 hours of music nonstop, as fast as the computer can go. Run it in release: cargo test -p audiohowl --release -- --ignored
#[test]
#[ignore = "takes a few minutes: cargo test -p audiohowl --release -- --ignored"]
fn twenty_four_hours_nonstop_stays_the_same() {
    let _alone = alone();
    long_run(24.0);
}

/// A reader that can't jump around, like a download in progress.
struct OneWay(std::io::Cursor<Vec<u8>>);
impl Read for OneWay {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = buf.len().min(4096);
        self.0.read(&mut buf[..n])
    }
}

/// The kinds of audio music sites and links send, played as they download (when ffmpeg is here to make them).
#[test]
fn streamed_songs_of_every_common_kind_play() {
    let _alone = alone();
    let d = dir();
    for (k, (name, ext, args)) in [
        ("webm", Some("webm"), vec!["-c:a", "libopus", "-f", "webm"]),
        ("opus in ogg", Some("opus"), vec!["-c:a", "libopus", "-f", "ogg"]),
        ("m4a", Some("m4a"), vec!["-c:a", "aac", "-movflags", "+faststart", "-f", "mp4"]),
        (
            "m4a in pieces (like YouTube)",
            Some("m4a"),
            vec!["-c:a", "aac", "-movflags", "frag_keyframe+empty_moov+default_base_moof", "-f", "mp4"],
        ),
        ("mp3", Some("mp3"), vec!["-c:a", "libmp3lame", "-f", "mp3"]),
        ("mp3 with no name", None, vec!["-c:a", "libmp3lame", "-f", "mp3"]),
        ("ogg vorbis", Some("ogg"), vec!["-c:a", "libvorbis", "-f", "ogg"]),
        ("flac", Some("flac"), vec!["-c:a", "flac", "-f", "flac"]),
    ]
    .into_iter()
    .enumerate()
    {
        let f = d.join(format!("s{k}.bin"));
        let made = std::process::Command::new("ffmpeg")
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
                "48000",
            ])
            .args(&args)
            .arg(&f)
            .status();
        if !made.is_ok_and(|s| s.success()) {
            eprintln!("skipped {name}: ffmpeg could not make it");
            continue;
        }
        let data = std::fs::read(&f).unwrap();
        let (player, mut out, events) = Player::new(Settings { even_loudness: false, ..Default::default() });
        player.play(
            1,
            Input::Stream { reader: Box::new(OneWay(std::io::Cursor::new(data))), ext: ext.map(str::to_string) },
        );
        let began = Instant::now();
        let mut sound = 0;
        while player.busy() && began.elapsed() < Duration::from_secs(10) {
            if player.stats().buffered_secs < 0.2 && !player.stats().decoded_all {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            if rms(&piece(&mut out)) > 0.05 {
                sound += 1;
            }
        }
        let ev = drain(&events);
        assert!(ev.contains(&Event::Started(1)), "{name}: {ev:?}");
        assert!(sound >= 140, "{name}: only {sound} pieces of sound out of 150");
    }
}

/// Skipping to a song that was got ready ahead starts it at once.
#[test]
fn skipping_to_the_song_got_ready_starts_it_at_once() {
    let _alone = alone();
    let d = dir();
    let a = tone(&d, "a.wav", 300.0, 0.3, 20.0, 48_000);
    let b = tone(&d, "b.wav", 600.0, 0.3, 20.0, 48_000);
    let (player, mut out, events) = Player::new(Settings { even_loudness: false, ..Default::default() });
    player.play(1, Input::File(a));
    player.preload(2, Input::File(b));
    wait_ready(&player);
    std::thread::sleep(Duration::from_millis(100));
    for _ in 0..10 {
        piece(&mut out);
    }
    assert_eq!(player.next_id(), Some(2));
    assert!(player.advance());
    assert_eq!(player.next_id(), None);
    // after the 30 ms fade, the new song is already there
    piece(&mut out);
    piece(&mut out);
    assert!(rms(&piece(&mut out)) > 0.1);
    assert_eq!(player.position().map(|p| p.0), Some(2));
    let ev = drain(&events);
    assert_eq!(ev, vec![Event::Started(1), Event::Ended(1), Event::Started(2)]);
    assert!(!player.advance());
}
