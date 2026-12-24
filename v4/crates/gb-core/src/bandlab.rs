//! BandLab songs. BandLab's pages are drawn in the browser, so yt-dlp and a page read don't always find the song.
//! BandLab's own public answers (the ones its website uses) give each song's mix as a plain audio file, which plays
//! like any link to a file. That file's address runs out, so a song kept in the queue or a playlist is looked up
//! again when it plays (it keeps its BandLab page).
use crate::music::Track;
use serde_json::Value;

/// Is this a BandLab link?
pub fn is_bandlab(link: &str) -> bool {
    let rest = link.trim().strip_prefix("https://").or_else(|| link.trim().strip_prefix("http://")).unwrap_or("");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    host == "bandlab.com" || host.ends_with(".bandlab.com")
}
fn uuid_in(s: &str) -> Option<String> {
    let b = s.as_bytes();
    (0..b.len().saturating_sub(35)).find_map(|i| {
        let part = &s[i..i + 36];
        let ok = part
            .char_indices()
            .all(|(k, c)| if [8, 13, 18, 23].contains(&k) { c == '-' } else { c.is_ascii_hexdigit() });
        ok.then(|| part.to_lowercase())
    })
}
/// BandLab's answers to ask for a song or post link (`/post/<id>`, `/track/<id>`, `/embed/?id=<id>`), in order.
/// Empty for other BandLab pages (albums, profiles), which are left to yt-dlp.
pub fn targets(link: &str) -> Vec<String> {
    if !is_bandlab(link) {
        return Vec::new();
    }
    let rest = link.trim().split_once("://").map(|(_, r)| r).unwrap_or("");
    let path = rest.split_once('/').map(|(_, p)| format!("/{p}")).unwrap_or_default();
    let (path_only, query) = path.split_once('?').unwrap_or((&path, ""));
    let lower = path_only.to_lowercase();
    let Some(id) = uuid_in(path_only).or_else(|| (lower.starts_with("/embed")).then(|| uuid_in(query)).flatten())
    else {
        return Vec::new();
    };
    let kinds: &[&str] = if lower.starts_with("/post/") {
        &["posts"]
    } else if lower.starts_with("/track") || lower.starts_with("/song") {
        &["songs", "posts"]
    } else if lower.starts_with("/embed") {
        &["posts", "songs"]
    } else {
        return Vec::new();
    };
    kinds.iter().map(|k| format!("https://www.bandlab.com/api/v1.3/{k}/{id}")).collect()
}
/// The song in BandLab's answer, or None when it holds no song (a video or text post). Only BandLab's own files play.
pub fn song(answer: &Value, page: &str) -> Option<Track> {
    let rev = &answer["revision"];
    let file = rev["mixdown"]["file"].as_str()?;
    let host = file.strip_prefix("https://")?.split('/').next()?;
    if !(host == "bandlab.com" || host.ends_with(".bandlab.com")) {
        return None;
    }
    let text = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let title = text(&rev["song"]["name"]).or_else(|| text(&answer["name"])).or_else(|| text(&rev["title"]));
    let artist = text(&rev["creator"]["name"])
        .or_else(|| text(&answer["author"]["name"]))
        .or_else(|| text(&answer["creator"]["name"]));
    let seconds = rev["mixdown"]["duration"].as_f64().map(|d| d.round() as i64).filter(|s| *s > 0);
    Some(Track {
        title: title.unwrap_or_else(|| "BandLab song".into()).chars().take(200).collect(),
        artist: artist.map(|a| a.chars().take(100).collect()),
        seconds,
        source: "link".into(),
        url: Some(file.to_string()),
        page: Some(page.trim().to_string()),
        site: Some("BandLab".into()),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn links_and_answers() {
        assert!(is_bandlab("https://www.bandlab.com/post/fc99fa23-1d66-48f0-854d-3438f04b6da3"));
        assert!(!is_bandlab("https://notbandlab.com/x"));
        assert_eq!(
            targets("https://www.bandlab.com/post/fc99fa23-1d66-48f0-854d-3438f04b6da3?sharedKey=x"),
            ["https://www.bandlab.com/api/v1.3/posts/fc99fa23-1d66-48f0-854d-3438f04b6da3"]
        );
        assert_eq!(
            targets("https://bandlab.com/track/75d92019-a58f-4544-aa1b-4f1c02b9511f?revId=1"),
            [
                "https://www.bandlab.com/api/v1.3/songs/75d92019-a58f-4544-aa1b-4f1c02b9511f",
                "https://www.bandlab.com/api/v1.3/posts/75d92019-a58f-4544-aa1b-4f1c02b9511f"
            ]
        );
        assert_eq!(
            targets("https://www.bandlab.com/embed/?id=fc99fa23-1d66-48f0-854d-3438f04b6da3"),
            [
                "https://www.bandlab.com/api/v1.3/posts/fc99fa23-1d66-48f0-854d-3438f04b6da3",
                "https://www.bandlab.com/api/v1.3/songs/fc99fa23-1d66-48f0-854d-3438f04b6da3"
            ]
        );
        assert!(targets("https://www.bandlab.com/explore").is_empty());
        let post = json!({ "revision": { "song": { "name": "SONG SONG" }, "creator": { "name": "Maker" }, "mixdown": { "duration": 141.2, "file": "https://static.bandlab.com/revisions-formatted/a/a.m4a" } } });
        let t = song(&post, "https://bandlab.com/track/x").unwrap();
        assert_eq!(
            (t.title.as_str(), t.artist.as_deref(), t.seconds, t.site.as_deref()),
            ("SONG SONG", Some("Maker"), Some(141), Some("BandLab"))
        );
        assert!(song(&json!({ "revision": { "mixdown": { "file": "https://evil.example/x.m4a" } } }), "p").is_none());
    }
}
