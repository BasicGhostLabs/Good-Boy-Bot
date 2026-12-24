//! Looking songs up with yt-dlp: a link, a playlist link or a search by name. The voice layer uses it when someone
//! asks for a song in Discord, and the launcher's Music page uses it to search and to import playlists.
use crate::voice::run;
use gb_core::music::Track;
use std::path::Path;
use std::time::Duration;

fn name() -> &'static str {
    if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}
/// Where yt-dlp is: YTDLP_PATH, the bot's own copy in `tools`, or one installed on the computer. Downloads the bot's
/// own copy when there is none.
pub async fn find_ytdlp(web: &reqwest::Client, tools: &Path) -> Result<String, String> {
    let own = tools.join(name());
    let tries = [std::env::var("YTDLP_PATH").ok(), Some(own.to_string_lossy().into_owned()), Some(name().to_string())];
    for bin in tries.into_iter().flatten() {
        if (bin.contains('/') || bin.contains('\\')) && !Path::new(&bin).exists() {
            continue;
        }
        if let Ok((0, _, _)) = run(&bin, &["--version"], 15).await {
            if Path::new(&bin) == own {
                keep_fresh(&own).await;
            }
            return Ok(bin);
        }
    }
    let file = if cfg!(windows) {
        "yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else if cfg!(target_os = "linux") {
        "yt-dlp_linux"
    } else {
        return Err("yt-dlp has no ready-made program for this computer. Install it yourself and restart.".into());
    };
    let fail = || "Couldn't download yt-dlp from GitHub. Check the internet connection and try again.".to_string();
    let r = web
        .get(format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{file}"))
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(|_| fail())?;
    if !r.status().is_success() {
        return Err(fail());
    }
    let body = r.bytes().await.map_err(|_| fail())?;
    if body.len() < 500_000 {
        return Err("The yt-dlp download looks broken. Try again in a minute.".into());
    }
    std::fs::create_dir_all(tools).map_err(|e| e.to_string())?;
    std::fs::write(&own, &body).map_err(|e| format!("yt-dlp could not be saved ({e})"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o755));
    }
    Ok(own.to_string_lossy().into_owned())
}
/// The audio yt-dlp is asked for: Opus first (the sound Discord itself uses, at the rate it uses, so nothing has to
/// be resampled), then the best other audio, then anything with sound in it.
pub(crate) const AUDIO_FORMAT: &str = "bestaudio[acodec=opus]/bestaudio/best";

/// YouTube changes often and an old yt-dlp only gets its low-quality copies (or nothing), so the bot's own copy
/// updates itself once a day. A copy installed on the computer is left to whoever installed it.
async fn keep_fresh(own: &Path) {
    static UPDATING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    const DAY: Duration = Duration::from_secs(24 * 60 * 60);
    let stale = |f: &Path| {
        std::fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|age| age > DAY)
    };
    if !stale(own) {
        return;
    }
    let _one = UPDATING.lock().await;
    if !stale(own) {
        return;
    }
    let bin = own.to_string_lossy().into_owned();
    match run(&bin, &["-U", "--no-warnings"], 120).await {
        Ok((0, _, _)) => {}
        Ok((_, out, err)) => eprintln!("music: yt-dlp could not update itself: {}", format!("{out}{err}").trim()),
        Err(why) => eprintln!("music: yt-dlp could not update itself: {why}"),
    }
    // tried again tomorrow either way, so a failed update never slows every song down
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(own) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
}

/// yt-dlp needs a JavaScript program to get YouTube's full-quality audio; without one it only gets the low-quality
/// copies. Uses Deno, Node or Bun when the computer has one, and otherwise downloads Deno into `tools` once.
/// Gives the extra yt-dlp options that point at it (none if there is no way to get one).
pub(crate) async fn js_runtime(web: &reqwest::Client, tools: &Path) -> Vec<String> {
    static FOUND: tokio::sync::Mutex<Option<Vec<String>>> = tokio::sync::Mutex::const_new(None);
    let mut found = FOUND.lock().await;
    if let Some(args) = found.as_ref() {
        return args.clone();
    }
    let deno = tools.join(if cfg!(windows) { "deno.exe" } else { "deno" });
    let ours = |p: &Path| vec!["--js-runtimes".to_string(), format!("deno:{}", p.display())];
    let mut args = Vec::new();
    if run(&deno.to_string_lossy(), &["--version"], 15).await.is_ok_and(|r| r.0 == 0) {
        args = ours(&deno);
    } else {
        for name in ["deno", "node", "bun"] {
            if run(name, &["--version"], 15).await.is_ok_and(|r| r.0 == 0) {
                args = vec!["--js-runtimes".into(), name.into()];
                break;
            }
        }
    }
    if args.is_empty() {
        match get_deno(web, &deno).await {
            Ok(()) => args = ours(&deno),
            Err(why) => {
                eprintln!("music: {why} YouTube songs may sound worse until it can be downloaded.");
                return args;
            }
        }
    }
    *found = Some(args.clone());
    args
}
async fn get_deno(web: &reqwest::Client, to: &Path) -> Result<(), String> {
    let file = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "deno-x86_64-pc-windows-msvc.zip",
        ("windows", "aarch64") => "deno-aarch64-pc-windows-msvc.zip",
        ("linux", "x86_64") => "deno-x86_64-unknown-linux-gnu.zip",
        ("linux", "aarch64") => "deno-aarch64-unknown-linux-gnu.zip",
        ("macos", "x86_64") => "deno-x86_64-apple-darwin.zip",
        ("macos", "aarch64") => "deno-aarch64-apple-darwin.zip",
        _ => return Err("Deno has no ready-made program for this computer.".into()),
    };
    let fail = || "Couldn't download Deno (the JavaScript program yt-dlp needs for YouTube).".to_string();
    let r = web
        .get(format!("https://github.com/denoland/deno/releases/latest/download/{file}"))
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(|_| fail())?;
    if !r.status().is_success() {
        return Err(fail());
    }
    let body = r.bytes().await.map_err(|_| fail())?;
    let to = to.to_path_buf();
    tokio::task::spawn_blocking(move || unpack_one(&body, &to)).await.map_err(|_| fail())?
}
/// Takes the one program named like `to` out of a downloaded zip and saves it at `to`, ready to run.
fn unpack_one(zip: &[u8], to: &Path) -> Result<(), String> {
    let broken = || "The Deno download looks broken.".to_string();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|_| broken())?;
    let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut entry = zip.by_name(&name).map_err(|_| broken())?;
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let part = to.with_extension("part");
    let saved = (|| {
        let mut out = std::fs::File::create(&part)?;
        std::io::copy(&mut entry, &mut out)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))?;
        }
        std::fs::rename(&part, to)
    })();
    saved.map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("Deno could not be saved ({e})")
    })
}

/// Looks a song up: a link, a playlist link, or a search by name. Songs come back in the order found.
/// A BandLab song or post, from BandLab's own answer (see `gb_core::bandlab`). Also used to get a fresh address for
/// a BandLab song just before it plays.
pub async fn bandlab(web: &reqwest::Client, link: &str) -> Result<Track, String> {
    let mut busy = false;
    for t in gb_core::bandlab::targets(link) {
        let r = web
            .get(&t)
            .header("User-Agent", "Mozilla/5.0 (compatible; GoodBoyBot)")
            .header("Accept", "application/json")
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await;
        let Ok(r) = r else { continue };
        if matches!(r.status().as_u16(), 406 | 429) {
            busy = true;
        }
        if !r.status().is_success() {
            continue;
        }
        if let Some(song) = r.json::<serde_json::Value>().await.ok().and_then(|v| gb_core::bandlab::song(&v, link)) {
            return Ok(song);
        }
    }
    Err(if busy {
        "BandLab is busy right now. Try again in a minute.".into()
    } else {
        "Couldn't find a song in that BandLab link. Check that it's public and that it's a song, not a video or text post.".into()
    })
}
pub async fn resolve(web: &reqwest::Client, tools: &Path, query: &str) -> Result<Vec<Track>, String> {
    lookup(web, tools, query, 1).await.map(|(songs, _)| songs)
}
/// For the launcher's Music page: a search by name gives up to `count` songs to choose from; a link gives the song
/// or the whole playlist (and its name, when the site says). Makes its own connection, so it needs no bot running.
pub async fn search_songs(tools: &Path, query: &str, count: usize) -> Result<(Vec<Track>, Option<String>), String> {
    lookup(&reqwest::Client::new(), tools, query, count).await
}
/// The one lookup both use. Links to music services that cannot be played directly (Spotify, Apple Music, Deezer,
/// Pandora, Tidal, Amazon Music...) are read for the songs they name, and each is found on YouTube when it plays.
/// Everything else goes to yt-dlp, and a page it does not know is read for the song it names.
async fn lookup(
    web: &reqwest::Client,
    tools: &Path,
    query: &str,
    count: usize,
) -> Result<(Vec<Track>, Option<String>), String> {
    let q: String = query.replace(['\r', '\n'], " ").trim().chars().take(500).collect();
    if q.is_empty() {
        return Err("Type a link or a song's name.".into());
    }
    let link = q.starts_with("https://") || q.starts_with("http://");
    if link && !gb_core::bandlab::targets(&q).is_empty() {
        return bandlab(web, &q).await.map(|t| (vec![t], None));
    }
    if link {
        if let Some(found) = crate::links::read(web, &q).await? {
            return Ok(found);
        }
    }
    let bin = find_ytdlp(web, tools).await?;
    let js = js_runtime(web, tools).await;
    let lower = q.to_lowercase();
    let list = link
        && (lower.contains("list=")
            || lower.contains("/sets/")
            || lower.contains("/playlist")
            || lower.contains("/album/"));
    let search = format!("ytsearch{}:{q}", count.clamp(1, 25));
    let mut args: Vec<&str> = js.iter().map(String::as_str).collect();
    args.extend(if !link {
        vec!["-J", "--flat-playlist", "--no-warnings", &search]
    } else if list {
        vec!["-J", "--flat-playlist", "--no-warnings", "--playlist-end", "100", &q]
    } else {
        vec!["-J", "--no-playlist", "--no-warnings", "--skip-download", "-f", AUDIO_FORMAT, &q]
    });
    let (code, out, err) = run(&bin, &args, if list { 90 } else { 45 }).await?;
    if code != 0 {
        // a site yt-dlp does not know: its page may still say which song it is
        if link && err.to_lowercase().contains("unsupported url") {
            if let Some(found) = crate::links::read_page(web, &q).await {
                return Ok(found);
            }
        }
        return Err(if link {
            gb_core::music::ytdlp_refusal(&err)
        } else {
            "The search did not work right now. Try again in a minute.".into()
        });
    }
    let j: serde_json::Value =
        serde_json::from_str(&out).map_err(|_| "Couldn't read that link's details.".to_string())?;
    let name = j["title"].as_str().filter(|t| list && !t.is_empty()).map(str::to_string);
    Ok((gb_core::music::tracks_from_ytdlp(&j, 100)?, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    #[test]
    fn deno_comes_out_of_its_zip_ready_to_run() {
        let mut raw = Vec::new();
        {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut raw));
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            z.start_file("deno", opts).unwrap();
            z.write_all(&b"#!/bin/sh\necho deno 2.0\n".repeat(50)).unwrap();
            z.finish().unwrap();
        }
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("tools").join("deno");
        unpack_one(&raw, &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"#!/bin/sh\necho deno 2.0\n".repeat(50));
        #[cfg(unix)]
        assert!(std::process::Command::new(&to).output().unwrap().status.success());
        assert!(unpack_one(b"not a zip", &dir.path().join("x")).is_err());
        assert!(!dir.path().join("tools").join("deno.part").exists());
    }
}
