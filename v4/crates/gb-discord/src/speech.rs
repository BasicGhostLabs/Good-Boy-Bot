//! Making speech for text-to-speech. Natural voices come first: Piper, a small neural speech program that runs on the
//! bot's own computer (no account, no cost, works offline once a voice is fetched). It is fetched the first time it
//! is needed, together with each voice the first time someone uses it, and runs as its own program. Until a voice is
//! ready, and if anything goes wrong, Windows' own voices (System.Speech) or Google Translate's speech service speak
//! instead, each falling back to the other. Words are passed to programs through stdin or environment variables,
//! never spliced into a command.

use std::path::{Path, PathBuf};
use std::time::Duration;

const PS_SPEAK: &str = "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; if ($env:GB_TTS_VOICE) { try { $s.SelectVoice($env:GB_TTS_VOICE) } catch {} }; $s.Rate = [int]$env:GB_TTS_RATE; $s.Volume = 100; $f = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(48000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Stereo); $s.SetOutputToWaveFile($env:GB_TTS_OUT, $f); $s.Speak($env:GB_TTS_TEXT); $s.Dispose()";
const PS_VOICES: &str = "Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).GetInstalledVoices() | ForEach-Object { $_.VoiceInfo.Name }";

/// "auto" (and "natural") is natural voices, with Windows' voices on Windows and Google elsewhere as the backup.
pub fn chosen(setting: &str) -> &'static str {
    match setting {
        "windows" => "windows",
        "google" => "google",
        _ => "natural",
    }
}

/// Piper's own release: the program plus the pronunciation data it needs. Pinned, so it never changes under the bot.
const PIPER_RELEASE: &str = "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/";
/// The voice library. Voices there were retrained in 2026 so their whole history allows commercial use; a copy is
/// checked for that (its MODEL_CARD) before it is used.
const VOICE_LIBRARY: &str = "https://huggingface.co/rhasspy/piper-voices/resolve/main/";
fn piper_asset() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("piper_windows_amd64.zip"),
        ("linux", "x86_64") => Some("piper_linux_x86_64.tar.gz"),
        ("linux", "aarch64") => Some("piper_linux_aarch64.tar.gz"),
        _ => None,
    }
}
fn piper_exe(tools: &Path) -> PathBuf {
    tools.join("piper").join(if cfg!(windows) { "piper.exe" } else { "piper" })
}
fn voice_base(tools: &Path, v: &gb_core::tts::NaturalVoice) -> PathBuf {
    tools.join("voices").join(v.path.rsplit('/').next().unwrap_or(v.path))
}
/// A voice's files, once fetched and checked.
fn voice_ready(tools: &Path, v: &gb_core::tts::NaturalVoice) -> Option<PathBuf> {
    let base = voice_base(tools, v);
    let model = base.with_extension("onnx");
    let ok = [model.clone(), base.with_extension("onnx.json"), base.with_extension("card")].iter().all(|f| f.is_file());
    ok.then_some(model)
}
/// What is being fetched right now, so a voice is fetched once even when several messages want it.
fn fetching() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    static F: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::OnceLock::new();
    F.get_or_init(Default::default)
}
async fn download(web: &reqwest::Client, url: &str, to: &Path, most: u64) -> Result<(), String> {
    use futures_util::StreamExt;
    let r = web
        .get(url)
        .timeout(Duration::from_secs(900))
        .send()
        .await
        .map_err(|_| format!("couldn't reach {}", url.split('/').nth(2).unwrap_or("the download site")))?;
    if !r.status().is_success() {
        return Err(format!("the download answered {}", r.status().as_u16()));
    }
    let part = to.with_extension("part");
    let mut file = tokio::fs::File::create(&part).await.map_err(|e| format!("couldn't save the download ({e})"))?;
    let (mut got, mut body) = (0u64, r.bytes_stream());
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|_| "the download was cut off".to_string())?;
        got += chunk.len() as u64;
        if got > most {
            let _ = tokio::fs::remove_file(&part).await;
            return Err("the download was bigger than expected".into());
        }
        tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
            .await
            .map_err(|e| format!("couldn't save the download ({e})"))?;
    }
    drop(file);
    tokio::fs::rename(&part, to).await.map_err(|e| format!("couldn't save the download ({e})"))
}
/// Fetches Piper (once) and unpacks it into the tools folder.
async fn fetch_engine(web: &reqwest::Client, tools: &Path) -> Result<(), String> {
    if piper_exe(tools).is_file() {
        return Ok(());
    }
    let asset = piper_asset().ok_or("natural voices aren't available on this kind of computer")?;
    std::fs::create_dir_all(tools).map_err(|e| format!("the tools folder could not be made ({e})"))?;
    let file = tools.join(asset);
    download(web, &format!("{PIPER_RELEASE}{asset}"), &file, 200 << 20).await?;
    let unpacked = if asset.ends_with(".zip") {
        let tools = tools.to_path_buf();
        let f = file.clone();
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            let mut zip =
                zip::ZipArchive::new(std::fs::File::open(&f).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            for k in 0..zip.len() {
                let mut entry = zip.by_index(k).map_err(|e| e.to_string())?;
                let Some(rel) = entry.enclosed_name() else { continue };
                let out = tools.join(rel);
                if entry.is_dir() {
                    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
                    continue;
                }
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut w).map_err(|e| e.to_string())?;
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r)
    } else {
        let st = tokio::process::Command::new("tar")
            .arg("-xzf")
            .arg(&file)
            .arg("-C")
            .arg(tools)
            .status()
            .await
            .map_err(|e| e.to_string())?;
        if st.success() {
            Ok(())
        } else {
            Err("tar could not unpack it".into())
        }
    };
    let _ = std::fs::remove_file(&file);
    unpacked.map_err(|e| format!("the speech program could not be unpacked ({e})"))?;
    if !piper_exe(tools).is_file() {
        return Err("the speech program was not where it should be after unpacking".into());
    }
    Ok(())
}
/// Fetches one voice (its model, settings and license card) and checks the card: a copy still trained from a voice
/// whose license forbids commercial use is not kept.
async fn fetch_voice(web: &reqwest::Client, tools: &Path, v: &gb_core::tts::NaturalVoice) -> Result<(), String> {
    if voice_ready(tools, v).is_some() {
        return Ok(());
    }
    let base = voice_base(tools, v);
    std::fs::create_dir_all(tools.join("voices")).map_err(|e| format!("the voices folder could not be made ({e})"))?;
    let card = base.with_extension("card.check");
    let dir = v.path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    download(web, &format!("{VOICE_LIBRARY}{dir}/MODEL_CARD"), &card, 1 << 20).await?;
    let text = std::fs::read_to_string(&card).unwrap_or_default().to_lowercase();
    if text.contains("lessac") || text.contains("ryan") {
        let _ = std::fs::remove_file(&card);
        return Err(format!("the copy of {} in the voice library is an older one we can't use yet", v.label));
    }
    download(web, &format!("{VOICE_LIBRARY}{}.onnx.json", v.path), &base.with_extension("onnx.json"), 1 << 20).await?;
    download(web, &format!("{VOICE_LIBRARY}{}.onnx", v.path), &base.with_extension("onnx"), 300 << 20).await?;
    std::fs::rename(&card, base.with_extension("card")).map_err(|e| format!("couldn't save the voice ({e})"))
}
/// Starts fetching what a natural voice needs, in the background. Speech carries on in a backup voice meanwhile.
pub fn prepare(web: &reqwest::Client, tools: &Path, v: &'static gb_core::tts::NaturalVoice) {
    if !fetching().lock().unwrap_or_else(|p| p.into_inner()).insert(v.path.to_string()) {
        return;
    }
    let (web, tools) = (web.clone(), tools.to_path_buf());
    tokio::spawn(async move {
        let got = async {
            fetch_engine(&web, &tools).await?;
            fetch_voice(&web, &tools, v).await
        }
        .await;
        if let Err(why) = got {
            eprintln!("natural voice {}: {why}", v.label);
        }
        fetching().lock().unwrap_or_else(|p| p.into_inner()).remove(v.path);
    });
}
/// Natural speech: Piper reads the words from stdin and writes raw 16-bit sound, which is turned into the 48 kHz
/// stereo WAV that Discord's voice wants.
async fn natural(cache: &Path, tools: &Path, model: &Path, text: &str, rate: i64) -> Result<PathBuf, String> {
    let exe = piper_exe(tools);
    let conf: serde_json::Value = std::fs::read(model.with_extension("onnx.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let rate_in = conf["audio"]["sample_rate"].as_u64().unwrap_or(22_050) as u32;
    let scale = conf["inference"]["length_scale"].as_f64().unwrap_or(1.0) * (1.0 - rate.clamp(-10, 10) as f64 * 0.035);
    let dir = exe.parent().unwrap_or(tools).to_path_buf();
    let mut cmd = tokio::process::Command::new(&exe);
    cmd.arg("--model")
        .arg(model)
        .arg("--espeak_data")
        .arg(dir.join("espeak-ng-data"))
        .arg("--output_raw")
        .arg("--length_scale")
        .arg(format!("{scale:.3}"))
        .current_dir(&dir)
        .env("LD_LIBRARY_PATH", &dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let mut child = cmd.spawn().map_err(|e| format!("the natural voice program could not start ({e})"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let line = format!("{}\n", text.replace(['\r', '\n'], " "));
        tokio::io::AsyncWriteExt::write_all(&mut stdin, line.as_bytes())
            .await
            .map_err(|e| format!("the natural voice program stopped ({e})"))?;
    }
    let out = match tokio::time::timeout(Duration::from_secs(30), child.wait_with_output()).await {
        Ok(Ok(o)) if o.status.success() && o.stdout.len() > 100 => o.stdout,
        Ok(Ok(o)) => {
            return Err(format!(
                "the natural voice made no sound: {}",
                String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("").chars().take(200).collect::<String>()
            ))
        }
        Ok(Err(e)) => return Err(format!("the natural voice program failed ({e})")),
        Err(_) => return Err("the natural voice took too long".into()),
    };
    let samples: Vec<i16> = out.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    let file = new_file(cache, "wav")?;
    std::fs::write(&file, wav_48k_stereo(&samples, rate_in))
        .map_err(|e| format!("the speech could not be saved ({e})"))?;
    Ok(file)
}
/// Mono sound at any rate, as a 48 kHz stereo 16-bit WAV file (straight-line in-between samples: speech has
/// nothing up where that would be heard).
pub fn wav_48k_stereo(mono: &[i16], rate_in: u32) -> Vec<u8> {
    let out_len =
        if mono.is_empty() || rate_in == 0 { 0 } else { (mono.len() as u64 * 48_000 / rate_in as u64) as usize };
    let mut data = Vec::with_capacity(out_len * 4);
    for k in 0..out_len {
        let pos = k as f64 * rate_in as f64 / 48_000.0;
        let i = pos as usize;
        let f = pos - i as f64;
        let a = mono[i.min(mono.len() - 1)] as f64;
        let b = mono[(i + 1).min(mono.len() - 1)] as f64;
        let v = (a + (b - a) * f).round().clamp(i16::MIN as f64, i16::MAX as f64) as i16;
        data.extend_from_slice(&v.to_le_bytes());
        data.extend_from_slice(&v.to_le_bytes());
    }
    let mut w = Vec::with_capacity(44 + data.len());
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&48_000u32.to_le_bytes());
    w.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
    w.extend_from_slice(&4u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&(data.len() as u32).to_le_bytes());
    w.extend_from_slice(&data);
    w
}
async fn powershell(script: &str, env: &[(&str, String)], seconds: u64) -> Result<String, String> {
    let mut cmd = tokio::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    for (k, v) in env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    match tokio::time::timeout(Duration::from_secs(seconds), cmd.output()).await {
        Ok(Ok(o)) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).into_owned()),
        Ok(Ok(o)) => Err(format!(
            "Windows speech failed: {}",
            String::from_utf8_lossy(&o.stderr).trim().chars().take(200).collect::<String>()
        )),
        Ok(Err(e)) => Err(format!("could not start PowerShell: {e}")),
        Err(_) => Err("Windows speech timed out".into()),
    }
}
/// The voices installed on this computer (Windows only).
pub async fn voices() -> Vec<String> {
    if !cfg!(windows) {
        return Vec::new();
    }
    powershell(PS_VOICES, &[], 15)
        .await
        .map(|o| o.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}
fn new_file(cache: &Path, ext: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(cache).map_err(|e| format!("the speech folder could not be made ({e})"))?;
    Ok(cache.join(format!("tts-{}-{:x}.{ext}", super::now_ms(), fastrand::u32(..))))
}
async fn windows(cache: &Path, text: &str, voice: Option<&str>, rate: i64) -> Result<PathBuf, String> {
    let file = new_file(cache, "wav")?;
    let env = [
        ("GB_TTS_TEXT", text.to_string()),
        ("GB_TTS_OUT", file.to_string_lossy().into_owned()),
        ("GB_TTS_VOICE", voice.unwrap_or("").to_string()),
        ("GB_TTS_RATE", rate.to_string()),
    ];
    match powershell(PS_SPEAK, &env, 20).await {
        Ok(_) if std::fs::metadata(&file).is_ok_and(|m| m.len() > 44) => Ok(file),
        Ok(_) => {
            let _ = std::fs::remove_file(&file);
            Err("the speech engine produced no audio".into())
        }
        Err(e) => {
            let _ = std::fs::remove_file(&file);
            Err(e)
        }
    }
}
/// Text cut into pieces Google's service accepts (about 190 characters), at punctuation or spaces.
pub fn pieces(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while rest.chars().count() > 190 {
        let head: String = rest.chars().take(190).collect();
        let cut = head
            .rfind([',', '.', '?', '!', ';', ':'])
            .filter(|n| *n > 60)
            .or_else(|| head.rfind(' '))
            .map(|n| n + 1)
            .unwrap_or(head.len());
        out.push(rest[..cut].trim().to_string());
        rest = rest[cut..].trim();
    }
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
    out
}
async fn google(web: &reqwest::Client, cache: &Path, text: &str, lang: &str, slow: bool) -> Result<PathBuf, String> {
    let mut bytes = Vec::new();
    let parts = pieces(text);
    for (idx, part) in parts.iter().enumerate() {
        let r = web
            .get("https://translate.google.com/translate_tts")
            .query(&[
                ("ie", "UTF-8"),
                ("q", part.as_str()),
                ("tl", lang),
                ("client", "tw-ob"),
                ("ttsspeed", if slow { "0.24" } else { "1" }),
                ("total", &parts.len().to_string()),
                ("idx", &idx.to_string()),
                ("textlen", &part.chars().count().to_string()),
            ])
            .header("User-Agent", "Mozilla/5.0")
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|_| "I couldn't reach Google's speech service".to_string())?;
        if !r.status().is_success() {
            return Err(format!("Google's speech service answered {}", r.status().as_u16()));
        }
        bytes.extend_from_slice(&r.bytes().await.map_err(|_| "Google's speech answer was cut off".to_string())?);
    }
    if bytes.is_empty() {
        return Err("the speech engine produced no audio".into());
    }
    let file = new_file(cache, "mp3")?;
    std::fs::write(&file, bytes).map_err(|e| format!("the speech could not be saved ({e})"))?;
    Ok(file)
}
/// The tools folder (next to the music cache in the bot's data folder).
fn tools_of(cache: &Path) -> PathBuf {
    cache.parent().map(|p| p.join("tools")).unwrap_or_else(|| cache.join("tools"))
}
/// Speech as an audio file: the natural voice when it is ready (fetching it in the background when it isn't), then the
/// chosen backup and the other one.
#[allow(clippy::too_many_arguments)]
pub async fn synth(
    web: &reqwest::Client,
    cache: &Path,
    provider: &str,
    text: &str,
    lang: &str,
    voice: Option<&str>,
    natural_voice: &str,
    rate: i64,
    slow: bool,
) -> Result<(PathBuf, &'static str), String> {
    let first = chosen(provider);
    let mut last = String::from("no speech provider is available on this system");
    if first == "natural" {
        let tools = tools_of(cache);
        let v = gb_core::tts::natural(natural_voice).or_else(|| gb_core::tts::natural(gb_core::tts::DEFAULT_VOICE));
        if let Some(v) = v {
            match (piper_exe(&tools).is_file(), voice_ready(&tools, v)) {
                (true, Some(model)) => match natural(cache, &tools, &model, text, rate).await {
                    Ok(f) => return Ok((f, "natural")),
                    Err(e) => {
                        eprintln!("TTS natural voice failed: {e}");
                        last = e;
                    }
                },
                _ => prepare(web, &tools, v),
            }
        }
    }
    // backups: Windows' voices first on Windows (unless Google was chosen), Google first elsewhere
    let order = if first == "google" || !cfg!(windows) { ["google", "windows"] } else { ["windows", "google"] };
    for p in order {
        if p == "windows" && !cfg!(windows) {
            continue;
        }
        let got = if p == "windows" {
            windows(cache, text, voice, rate).await
        } else {
            google(web, cache, text, lang, slow).await
        };
        match got {
            Ok(f) => return Ok((f, if p == "windows" { "windows" } else { "google" })),
            Err(e) => {
                eprintln!("TTS provider {p} failed: {e}");
                last = e;
            }
        }
    }
    Err(last)
}
/// `/tts diagnose`: every step, with what is wrong.
pub async fn diagnose(
    web: &reqwest::Client,
    cache: &Path,
    provider: &str,
    voice: Option<&str>,
    lang: &str,
    natural_voice: &str,
) -> String {
    let mut lines = vec![
        "✅ voice support is built in".to_string(),
        format!("Engine: **{}** (setting: {provider}, platform: {})", chosen(provider), std::env::consts::OS),
    ];
    if chosen(provider) == "natural" {
        let tools = tools_of(cache);
        let v = gb_core::tts::natural(natural_voice).or_else(|| gb_core::tts::natural(gb_core::tts::DEFAULT_VOICE));
        lines.push(match (piper_asset(), piper_exe(&tools).is_file()) {
            (None, _) => "⚠️ natural voices aren't available on this kind of computer, so a backup voice speaks".into(),
            (_, true) => "✅ the natural voice program is ready".into(),
            (_, false) => {
                "⏳ the natural voice program hasn't been fetched yet (it is fetched the first time someone speaks)"
                    .into()
            }
        });
        if let Some(v) = v {
            lines.push(if voice_ready(&tools, v).is_some() {
                format!("✅ voice **{}** is ready", v.label)
            } else {
                format!(
                    "⏳ voice **{}** is being fetched or hasn't been used yet; a backup voice speaks until it's ready",
                    v.label
                )
            });
            if piper_asset().is_some() {
                prepare(web, &tools, v);
            }
        }
    }
    if cfg!(windows) {
        let v = voices().await;
        lines.push(if v.is_empty() {
            "⚠️ no Windows voices found (or PowerShell is blocked)".into()
        } else {
            format!("Windows voices: {}", v.join(", ").chars().take(300).collect::<String>())
        });
    }
    let t = std::time::Instant::now();
    match synth(web, cache, provider, "Testing one two three.", lang, voice, natural_voice, 0, false).await {
        Ok((f, via)) => {
            lines.push(format!(
                "✅ speech test OK via **{via}**: {} bytes in {} ms",
                std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0),
                t.elapsed().as_millis()
            ));
            let _ = std::fs::remove_file(f);
        }
        Err(e) => lines.push(format!("❌ speech test FAILED: {e}")),
    }
    lines.join("\n")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn natural_speech_becomes_48k_stereo() {
        let mono: Vec<i16> = (0..22_050).map(|k| ((k % 100) as i16 - 50) * 100).collect();
        let w = wav_48k_stereo(&mono, 22_050);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes([w[24], w[25], w[26], w[27]]), 48_000);
        assert_eq!(u16::from_le_bytes([w[22], w[23]]), 2);
        // one second of sound stays one second long: 48,000 frames of 4 bytes
        assert_eq!(w.len() - 44, 48_000 * 4);
        assert!(wav_48k_stereo(&[], 22_050).len() == 44);
    }
    #[test]
    fn every_natural_voice_has_a_library_path_and_a_unique_name() {
        let mut seen = std::collections::HashSet::new();
        for v in gb_core::tts::NATURAL {
            assert!(seen.insert(v.label), "{} twice", v.label);
            let file = v.path.rsplit('/').next().unwrap();
            assert!(v.path.matches('/').count() == 4 && file.contains('-'), "{}", v.path);
        }
        assert!(gb_core::tts::natural(gb_core::tts::DEFAULT_VOICE).is_some());
        assert!(chosen("auto") == "natural" && chosen("windows") == "windows");
    }
    #[test]
    fn long_text_is_cut_into_pieces_google_accepts() {
        let t = format!("{}. {}", "a".repeat(150), "b".repeat(150));
        let p = pieces(&t);
        assert_eq!(p.len(), 2);
        assert!(p.iter().all(|x| x.chars().count() <= 190));
        assert_eq!(pieces("short"), ["short"]);
        assert_eq!(pieces(&"x".repeat(400)).len(), 3);
    }
}
