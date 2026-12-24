//! Social alerts for sites with no free feed: TikTok (new videos and lives), Instagram (new posts) and X (new
//! posts).
//!
//! These sites have no open feed, so Good Boy reads the same public pages a browser gets: TikTok's creator embed
//! (the box sites use to show someone's latest videos) and its live-room answer, and Instagram's public profile
//! answer. They can change without warning, so everything here reads them loosely: it looks for the pieces it needs
//! anywhere in the answer, and an answer it can't read is a failed check (tried again later), never a wrong post.
//!
//! Fetching is the Discord layer's job (`gb-discord/src/feeds.rs`); this file only reads what comes back, so it is
//! tested without a network.

use crate::integrations::FeedItem;
use serde_json::Value;

/// A TikTok name from what a member typed: `name`, `@name` or a tiktok.com link.
pub fn tiktok_name(raw: &str) -> Option<String> {
    profile_name(raw, &["tiktok.com/@", "tiktok.com/"], 2, 24, "_.")
}
/// An Instagram name from what a member typed: `name`, `@name` or an instagram.com link.
pub fn instagram_name(raw: &str) -> Option<String> {
    profile_name(raw, &["instagram.com/"], 1, 30, "_.")
}
fn profile_name(raw: &str, after: &[&str], lo: usize, hi: usize, extra: &str) -> Option<String> {
    let mut s = raw.trim();
    for a in after {
        if let Some(i) = s.find(a) {
            s = &s[i + a.len()..];
            break;
        }
    }
    let s = s.trim_start_matches('@');
    let s = s.split(['/', '?', '#']).next().unwrap_or("");
    let n = s.chars().count();
    ((lo..=hi).contains(&n)
        && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
        && !s.starts_with('.')
        && !s.ends_with('.'))
    .then(|| s.to_lowercase())
}
/// An X (Twitter) name from what a member typed: `name`, `@name` or an x.com / twitter.com link.
pub fn x_name(raw: &str) -> Option<String> {
    let n = profile_name(
        raw,
        &["x.com/", "twitter.com/", "vxtwitter.com/", "fxtwitter.com/", "fixupx.com/", "nitter.net/"],
        1,
        15,
        "_",
    )?;
    // pages of X itself, not accounts
    (!["home", "search", "explore", "i", "intent", "share", "settings", "messages", "notifications"]
        .contains(&n.as_str()))
    .then_some(n)
}
/// An X account's latest posts from FxTwitter's free public answer
/// (`https://api.fxtwitter.com/2/profile/name/statuses`, or `/media` for posts with pictures and videos only).
/// Replies and reposts are left out; the account's own posts are kept. A post with a GIF or a video links to
/// vxtwitter.com so it plays inside Discord; the rest link to x.com.
pub fn x_posts(body: &str, name: &str) -> Result<Vec<FeedItem>, String> {
    let d: Value =
        serde_json::from_str(body).map_err(|_| "X sent an answer I couldn't read. It will be tried again.")?;
    match d["code"].as_i64() {
        Some(404) => return Err("That X account doesn't exist, or it has no posts.".into()),
        Some(401 | 403) => return Err("That X account is private, so its posts can't be shown.".into()),
        Some(200) | None => {}
        Some(_) => return Err("X didn't answer. It will be tried again.".into()),
    }
    let Some(list) = d["results"].as_array() else {
        return Err("X sent an answer I couldn't read. It will be tried again.".into());
    };
    Ok(list
        .iter()
        .filter(|p| p["type"].as_str().is_none_or(|t| t == "status"))
        .filter(|p| p["reposted_by"].is_null())
        .filter(|p| {
            // a reply to someone else is left out; a thread (a reply to themselves) is kept
            let to = p["replying_to"]["screen_name"].as_str().or(p["replying_to"].as_str());
            to.is_none_or(|t| t.eq_ignore_ascii_case(name))
        })
        .filter_map(|p| {
            let id = text_of(p, &["id"]).filter(|i| i.chars().all(|c| c.is_ascii_digit()))?;
            let who = p["author"]["screen_name"].as_str().filter(|n| !n.is_empty()).unwrap_or(name).to_string();
            let nick = text_of(&p["author"], &["name", "screen_name"]).unwrap_or_else(|| format!("@{who}"));
            let moving = ["videos", "photos", "all"].iter().any(|k| {
                p["media"][*k]
                    .as_array()
                    .is_some_and(|m| m.iter().any(|x| matches!(x["type"].as_str(), Some("video" | "gif"))))
            });
            let site = if moving { "vxtwitter.com" } else { "x.com" };
            let text = p["text"].as_str().unwrap_or("");
            Some(FeedItem {
                id: format!("x-{id}"),
                title: if text.trim().is_empty() {
                    format!("🐦 {nick} posted on X")
                } else {
                    format!("🐦 {nick} posted on X: {}", clip(text, 180))
                },
                url: format!("https://{site}/{who}/status/{id}"),
                author: nick,
            })
        })
        .collect())
}
/// Every JSON object or array in the page's `<script>` tags.
fn scripts(html: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(open) = rest.find("<script") {
        let Some(gt) = rest[open..].find('>') else { break };
        let body_start = open + gt + 1;
        let Some(close) = rest[body_start..].find("</script>") else { break };
        let body = rest[body_start..body_start + close].trim();
        if body.starts_with('{') || body.starts_with('[') {
            if let Ok(v) = serde_json::from_str::<Value>(body) {
                out.push(v);
            }
        } else if let Some(eq) = body.find("= {").or_else(|| body.find("={")) {
            // window.__STATE__ = {...};
            let j = body[eq + 1..].trim().trim_end_matches(';');
            if let Ok(v) = serde_json::from_str::<Value>(j) {
                out.push(v);
            }
        }
        rest = &rest[body_start + close..];
    }
    out
}
/// The first array under one of these names, anywhere inside.
fn find_list<'a>(v: &'a Value, names: &[&str]) -> Option<&'a Vec<Value>> {
    match v {
        Value::Object(m) => {
            for n in names {
                if let Some(Value::Array(a)) = m.get(*n) {
                    if !a.is_empty() {
                        return Some(a);
                    }
                }
            }
            m.values().find_map(|x| find_list(x, names))
        }
        Value::Array(a) => a.iter().find_map(|x| find_list(x, names)),
        _ => None,
    }
}
/// The first object under one of these names, anywhere inside.
fn find_obj<'a>(v: &'a Value, names: &[&str]) -> Option<&'a Value> {
    match v {
        Value::Object(m) => {
            for n in names {
                if let Some(o @ Value::Object(_)) = m.get(*n) {
                    return Some(o);
                }
            }
            m.values().find_map(|x| find_obj(x, names))
        }
        Value::Array(a) => a.iter().find_map(|x| find_obj(x, names)),
        _ => None,
    }
}
fn text_of(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| match &v[*k] {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    })
}
fn clip(s: &str, max: usize) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= max {
        one
    } else {
        format!("{}…", one.chars().take(max - 1).collect::<String>())
    }
}
fn is_video_id(s: &str) -> bool {
    (15..=21).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit())
}
/// A creator's latest videos from TikTok's creator embed page (`https://www.tiktok.com/embed/@name`), newest first.
/// Pinned videos are in the list too, which is fine: they are seen once and never posted again.
pub fn tiktok_videos(html: &str, name: &str) -> Result<Vec<FeedItem>, String> {
    let low = html.to_ascii_lowercase();
    if low.contains("couldn't find this account")
        || low.contains("user not found")
        || low.contains("\"statuscode\":10202")
    {
        return Err("That TikTok account doesn't exist.".into());
    }
    if low.contains("this account is private") || low.contains("\"privateaccount\":true") {
        return Err("That TikTok account is private, so its videos can't be shown.".into());
    }
    let all = scripts(html);
    let nick = all
        .iter()
        .find_map(|v| find_obj(v, &["userInfo", "user", "author"]))
        .and_then(|u| text_of(u, &["nickname", "nickName", "uniqueId"]))
        .unwrap_or_else(|| format!("@{name}"));
    let mut out = Vec::new();
    if let Some(list) = all.iter().find_map(|v| find_list(v, &["videoList", "itemList", "items", "videos"])) {
        for x in list {
            let Some(id) = text_of(x, &["id", "videoId", "itemId", "aweme_id"]).filter(|i| is_video_id(i)) else {
                continue;
            };
            let desc = text_of(x, &["desc", "description", "title"]).unwrap_or_default();
            out.push(video(&id, name, &nick, &desc));
        }
    }
    if out.is_empty() {
        // the page as plain links: /@name/video/123...
        let mut seen = Vec::new();
        for (i, _) in html.match_indices("/video/") {
            let id: String = html[i + 7..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if is_video_id(&id) && !seen.contains(&id) {
                seen.push(id);
            }
        }
        out = seen.iter().map(|id| video(id, name, &nick, "")).collect();
    }
    if out.is_empty() && all.is_empty() {
        return Err("TikTok sent a page I couldn't read. It will be tried again.".into());
    }
    Ok(out)
}
fn video(id: &str, name: &str, nick: &str, desc: &str) -> FeedItem {
    FeedItem {
        id: format!("tt-{id}"),
        title: if desc.is_empty() {
            format!("🎵 {nick} posted a new TikTok")
        } else {
            format!("🎵 {nick} posted a new TikTok: {}", clip(desc, 180))
        },
        url: format!("https://www.tiktok.com/@{name}/video/{id}"),
        author: nick.to_string(),
    }
}
/// Whether a creator is live, from TikTok's live-room answer
/// (`https://www.tiktok.com/api-live/user/room/?aid=1988&sourceType=54&uniqueId=name`) or the `/@name/live` page.
/// Live is status 2; a live is one item, so each new live is posted once.
pub fn tiktok_live(body: &str, name: &str) -> Option<FeedItem> {
    let docs: Vec<Value> = match serde_json::from_str::<Value>(body) {
        Ok(v) => vec![v],
        Err(_) => scripts(body),
    };
    for d in &docs {
        let room = find_obj(d, &["liveRoom", "liveRoomInfo", "roomInfo"]);
        let user = find_obj(d, &["user", "owner"]);
        let status =
            room.and_then(|r| r["status"].as_i64()).or_else(|| user.and_then(|u| u["status"].as_i64())).unwrap_or(0);
        if status != 2 {
            continue;
        }
        let room_id = user
            .and_then(|u| text_of(u, &["roomId", "room_id"]))
            .or_else(|| room.and_then(|r| text_of(r, &["roomId", "id", "streamId"])))
            .filter(|r| r != "0")?;
        let nick = user.and_then(|u| text_of(u, &["nickname", "uniqueId"])).unwrap_or_else(|| format!("@{name}"));
        let title = room.and_then(|r| text_of(r, &["title"])).unwrap_or_else(|| "streaming now".into());
        return Some(FeedItem {
            id: format!("ttlive-{room_id}"),
            title: format!("🔴 {nick} is live on TikTok: {}", clip(&title, 150)),
            url: format!("https://www.tiktok.com/@{name}/live"),
            author: nick,
        });
    }
    None
}
/// An Instagram account's latest posts from its public profile answer
/// (`https://i.instagram.com/api/v1/users/web_profile_info/?username=name`, asked with Instagram's web app id).
pub fn instagram_posts(body: &str, name: &str) -> Result<Vec<FeedItem>, String> {
    let d: Value =
        serde_json::from_str(body).map_err(|_| "Instagram sent an answer I couldn't read. It will be tried again.")?;
    let user = &d["data"]["user"];
    if user.is_null() {
        return Err("That Instagram account doesn't exist.".into());
    }
    if user["is_private"].as_bool() == Some(true) {
        return Err("That Instagram account is private, so its posts can't be shown.".into());
    }
    let nick = text_of(user, &["full_name", "username"]).unwrap_or_else(|| format!("@{name}"));
    let edges = user["edge_owner_to_timeline_media"]["edges"].as_array().cloned().unwrap_or_default();
    Ok(edges
        .iter()
        .filter_map(|e| {
            let n = &e["node"];
            let code = text_of(n, &["shortcode", "code"])?;
            let caption = n["edge_media_to_caption"]["edges"][0]["node"]["text"].as_str().unwrap_or("").to_string();
            let what = if n["is_video"].as_bool() == Some(true) { "reel" } else { "post" };
            let kind = if what == "reel" { "reel" } else { "p" };
            Some(FeedItem {
                id: format!("ig-{code}"),
                title: if caption.trim().is_empty() {
                    format!("📸 {nick} shared a new {what}")
                } else {
                    format!("📸 {nick} shared a new {what}: {}", clip(&caption, 180))
                },
                url: format!("https://www.instagram.com/{kind}/{code}/"),
                author: nick.clone(),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_whatever_members_type() {
        assert_eq!(tiktok_name("@Some.Creator").as_deref(), Some("some.creator"));
        assert_eq!(tiktok_name("https://www.tiktok.com/@cook_ing/video/7301?lang=en").as_deref(), Some("cook_ing"));
        assert_eq!(tiktok_name("tiktok.com/@abc").as_deref(), Some("abc"));
        assert_eq!(tiktok_name("no spaces"), None);
        assert_eq!(tiktok_name("x"), None);
        assert_eq!(instagram_name("https://instagram.com/nasa/").as_deref(), Some("nasa"));
        assert_eq!(instagram_name("@Good.Boy").as_deref(), Some("good.boy"));
        assert_eq!(instagram_name(".bad"), None);
    }
    #[test]
    fn the_creator_embed_gives_the_latest_videos() {
        let html = r#"<html><head><script id="__FRONTITY_CONNECT_STATE__" type="application/json">{"source":{"data":{"/embed/@chef":{"userInfo":{"uniqueId":"chef","nickname":"Chef Max"},"videoList":[{"id":"7451234567890123456","desc":"Pasta   in 60 seconds #food"},{"id":"7449999999999999999","desc":""},{"id":"oops"}]}}}}</script></head></html>"#;
        let v = tiktok_videos(html, "chef").unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].id, "tt-7451234567890123456");
        assert_eq!(v[0].title, "🎵 Chef Max posted a new TikTok: Pasta in 60 seconds #food");
        assert_eq!(v[0].url, "https://www.tiktok.com/@chef/video/7451234567890123456");
        assert_eq!(v[1].title, "🎵 Chef Max posted a new TikTok");
    }
    #[test]
    fn a_page_without_the_list_still_gives_its_video_links() {
        let html = r#"<html><script>window.x = 1</script><a href="https://www.tiktok.com/@chef/video/7451234567890123456">a</a><a href="/@chef/video/7451234567890123456">again</a><a href="/@chef/video/7440000000000000001">b</a></html>"#;
        let v = tiktok_videos(html, "chef").unwrap();
        assert_eq!(
            v.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
            ["tt-7451234567890123456", "tt-7440000000000000001"]
        );
        assert_eq!(v[0].author, "@chef");
    }
    #[test]
    fn missing_private_and_unreadable_accounts_say_so() {
        assert!(tiktok_videos("<p>Couldn't find this account</p>", "x").unwrap_err().contains("doesn't exist"));
        assert!(tiktok_videos(r#"<script>{"privateAccount":true}</script>"#, "x").unwrap_err().contains("private"));
        assert!(tiktok_videos("<html>captcha</html>", "x").unwrap_err().contains("tried again"));
        // a readable page with no videos yet is fine
        assert_eq!(tiktok_videos(r#"<script>{"userInfo":{"nickname":"New"}}</script>"#, "x").unwrap(), vec![]);
    }
    #[test]
    fn a_live_is_posted_once_per_live() {
        let live = r#"{"data":{"user":{"roomId":"7452000000000000000","status":2,"nickname":"Chef Max","uniqueId":"chef"},"liveRoom":{"title":"Cooking  live!","status":2}},"statusCode":0}"#;
        let item = tiktok_live(live, "chef").unwrap();
        assert_eq!(item.id, "ttlive-7452000000000000000");
        assert_eq!(item.title, "🔴 Chef Max is live on TikTok: Cooking live!");
        assert_eq!(item.url, "https://www.tiktok.com/@chef/live");
        let off = r#"{"data":{"user":{"roomId":"","status":4},"liveRoom":{"status":4}},"statusCode":0}"#;
        assert_eq!(tiktok_live(off, "chef"), None);
        assert_eq!(tiktok_live("not json", "chef"), None);
        // the live page's own state works too
        let page = r#"<script id="SIGI_STATE" type="application/json">{"LiveRoom":{"liveRoomUserInfo":{"user":{"roomId":"99999","status":2,"nickname":"Max"},"liveRoom":{"title":"Hi","status":2}}}}</script>"#;
        assert_eq!(tiktok_live(page, "chef").unwrap().id, "ttlive-99999");
    }
    #[test]
    fn x_names() {
        assert_eq!(x_name("@NASA").as_deref(), Some("nasa"));
        assert_eq!(x_name("https://x.com/Good_Boy/status/123").as_deref(), Some("good_boy"));
        assert_eq!(x_name("https://twitter.com/elonmusk?lang=en").as_deref(), Some("elonmusk"));
        assert_eq!(x_name("vxtwitter.com/abc").as_deref(), Some("abc"));
        assert_eq!(x_name("https://x.com/home"), None);
        assert_eq!(x_name("way_too_long_for_x_names"), None);
        assert_eq!(x_name("no.dots"), None);
    }
    #[test]
    fn x_posts_videos_go_to_vxtwitter() {
        let body = r#"{"code":200,"results":[
            {"type":"status","id":"1900000000000000003","text":"Watch this launch","author":{"screen_name":"NASA","name":"NASA"},
             "media":{"videos":[{"type":"video","url":"https://video.twimg.com/a.mp4"}]}},
            {"type":"status","id":"1900000000000000002","text":"A gif","author":{"screen_name":"NASA","name":"NASA"},
             "media":{"photos":[{"type":"gif"}]}},
            {"type":"status","id":"1900000000000000001","text":"Just words","author":{"screen_name":"NASA","name":"NASA"}},
            {"type":"status","id":"1900000000000000000","text":"Picture","author":{"screen_name":"NASA","name":"NASA"},
             "media":{"photos":[{"type":"photo"}],"all":[{"type":"photo"}]}},
            {"type":"status","id":"1899999999999999999","text":"@someone yes","replying_to":{"screen_name":"someone"}},
            {"type":"status","id":"1899999999999999998","text":"thread part 2","replying_to":{"screen_name":"nasa"}},
            {"type":"status","id":"1899999999999999997","text":"theirs","reposted_by":{"screen_name":"NASA"}}
        ]}"#;
        let p = x_posts(body, "nasa").unwrap();
        let urls: Vec<&str> = p.iter().map(|i| i.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://vxtwitter.com/NASA/status/1900000000000000003",
                "https://vxtwitter.com/NASA/status/1900000000000000002",
                "https://x.com/NASA/status/1900000000000000001",
                "https://x.com/NASA/status/1900000000000000000",
                "https://x.com/nasa/status/1899999999999999998",
            ]
        );
        assert_eq!(p[0].id, "x-1900000000000000003");
        assert_eq!(p[0].title, "🐦 NASA posted on X: Watch this launch");
        assert!(x_posts(r#"{"code":404,"message":"NOT_FOUND"}"#, "x").unwrap_err().contains("doesn't exist"));
        assert!(x_posts("<html>", "x").unwrap_err().contains("tried again"));
        assert_eq!(x_posts(r#"{"code":200,"results":[]}"#, "x").unwrap(), vec![]);
    }
    #[test]
    fn instagram_posts_and_reels() {
        let body = r#"{"data":{"user":{"username":"nasa","full_name":"NASA","is_private":false,"edge_owner_to_timeline_media":{"edges":[{"node":{"shortcode":"DAbc1","is_video":true,"edge_media_to_caption":{"edges":[{"node":{"text":"Launch day"}}]}}},{"node":{"shortcode":"DAbc0","is_video":false,"edge_media_to_caption":{"edges":[]}}}]}}}}"#;
        let p = instagram_posts(body, "nasa").unwrap();
        assert_eq!(p[0].title, "📸 NASA shared a new reel: Launch day");
        assert_eq!(p[0].url, "https://www.instagram.com/reel/DAbc1/");
        assert_eq!(p[1].title, "📸 NASA shared a new post");
        assert_eq!(p[1].url, "https://www.instagram.com/p/DAbc0/");
        assert!(instagram_posts(r#"{"data":{"user":null}}"#, "x").unwrap_err().contains("doesn't exist"));
        assert!(instagram_posts(r#"{"data":{"user":{"is_private":true}}}"#, "x").unwrap_err().contains("private"));
        assert!(instagram_posts("<html>", "x").is_err());
    }
}
