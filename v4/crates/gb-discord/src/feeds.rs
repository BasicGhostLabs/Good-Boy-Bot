//! Fetching for the integrations module: feeds and live checks, only from public internet addresses, with a size
//! cap and a time limit (Good Boy 3's fetchText rules).

use gb_core::integrations::{feed_url, free_games_items, free_games_url, looks_like_feed, parse_feed, FeedItem};
use serde_json::Value;
use std::net::IpAddr;
use std::sync::Mutex;

/// The bot owner's Twitch app: (id, secret, token, token good until).
pub static TWITCH: Mutex<(String, String, String, i64)> = Mutex::new((String::new(), String::new(), String::new(), 0));

fn private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.octets()[0] == 100 && (64..128).contains(&v.octets()[1])
                || v.octets()[0] == 0
        }
        IpAddr::V6(v) => {
            v.is_loopback()
                || v.is_unspecified()
                || (v.segments()[0] & 0xfe00) == 0xfc00
                || (v.segments()[0] & 0xffc0) == 0xfe80
                || v.to_ipv4_mapped().is_some_and(|m| private_ip(IpAddr::V4(m)))
        }
    }
}
/// Refuses addresses on this computer or the local network.
async fn safe(url: &str) -> Result<reqwest::Url, String> {
    let u = reqwest::Url::parse(url).map_err(|_| "That is not a valid URL.".to_string())?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err("Only http and https addresses work.".into());
    }
    let host = u.host_str().ok_or("That is not a valid URL.")?.to_string();
    if host.eq_ignore_ascii_case("localhost") || host.ends_with(".local") || host.ends_with(".internal") {
        return Err("That address is on a private network.".into());
    }
    let port = u.port_or_known_default().unwrap_or(443);
    let addrs: Vec<_> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| "I couldn't find that address.".to_string())?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| private_ip(a.ip())) {
        return Err("That address is on a private network.".into());
    }
    Ok(u)
}
pub async fn text(web: &reqwest::Client, url: &str, max: usize) -> Result<String, String> {
    let u = safe(url).await?;
    let r = tokio::time::timeout(std::time::Duration::from_secs(10), web.get(u).send())
        .await
        .map_err(|_| "The server didn't answer in time.".to_string())?
        .map_err(|_| "I couldn't reach that server.".to_string())?;
    if !r.status().is_success() {
        return Err(format!("The server answered {}.", r.status().as_u16()));
    }
    let b = tokio::time::timeout(std::time::Duration::from_secs(10), r.bytes())
        .await
        .map_err(|_| "The server didn't answer in time.".to_string())?
        .map_err(|_| "The answer was cut off.".to_string())?;
    if b.len() > max {
        return Err("That response is too large.".into());
    }
    Ok(String::from_utf8_lossy(&b).into_owned())
}
async fn feed(web: &reqwest::Client, url: &str) -> Result<Vec<FeedItem>, String> {
    let xml = text(web, url, 2_000_000).await?;
    let items = parse_feed(&xml);
    if items.is_empty() && !looks_like_feed(&xml) {
        return Err("That doesn't look like an RSS/Atom feed.".into());
    }
    Ok(items)
}
async fn twitch_token(web: &reqwest::Client) -> Result<(String, String), String> {
    let (id, secret, token, until) = TWITCH.lock().unwrap().clone();
    if id.is_empty() || secret.is_empty() {
        return Err("Twitch alerts need the bot owner to add Twitch keys first: `/feed twitch-keys` (free from dev.twitch.tv/console).".into());
    }
    let now = crate::now_ms();
    if !token.is_empty() && now < until {
        return Ok((id, token));
    }
    let r = web
        .post("https://id.twitch.tv/oauth2/token")
        .query(&[("client_id", id.as_str()), ("client_secret", secret.as_str()), ("grant_type", "client_credentials")])
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .ok();
    let d: Option<Value> = match r {
        Some(r) if r.status().is_success() => r.json().await.ok(),
        _ => None,
    };
    let Some(t) = d.as_ref().and_then(|d| d["access_token"].as_str()).map(str::to_string) else {
        return Err(
            "Twitch didn't accept the bot's Twitch keys. The bot owner can enter them again with `/feed twitch-keys`."
                .into(),
        );
    };
    let secs = d.as_ref().and_then(|d| d["expires_in"].as_i64()).unwrap_or(3600);
    *TWITCH.lock().unwrap() = (id.clone(), secret, t.clone(), now + (secs - 120).max(60) * 1000);
    Ok((id, t))
}
/// Where bots ask who is live on Twitch: the company's one Twitch app, so owners need no Twitch keys of their own.
const TWITCH_VIA: &str = "https://basicghostlabs.com/v1/twitch/live";

/// Asks basicghostlabs.com. `check` also asks whether the name exists (when an alert is added).
async fn twitch_via_site(web: &reqwest::Client, login: &str, check: bool) -> Result<Value, String> {
    let mut q = vec![("logins", login.to_string())];
    if check {
        q.push(("check", "1".into()));
    }
    let r = web
        .get(std::env::var("GOODBOY_TWITCH_VIA").unwrap_or_else(|_| TWITCH_VIA.into()))
        .query(&q)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| "Basic Ghost Labs didn't answer about Twitch.".to_string())?;
    if !r.status().is_success() {
        return Err("Basic Ghost Labs didn't answer about Twitch.".into());
    }
    r.json().await.map_err(|_| "Basic Ghost Labs didn't answer about Twitch.".to_string())
}
fn has_own_twitch_keys() -> bool {
    let k = TWITCH.lock().unwrap();
    !k.0.is_empty() && !k.1.is_empty()
}
/// Who is live: asked of basicghostlabs.com first; the bot owner's own Twitch keys, if any, when that doesn't answer.
async fn twitch_live(web: &reqwest::Client, login: &str) -> Result<Vec<FeedItem>, String> {
    match twitch_via_site(web, login, false).await {
        Ok(d) => Ok(twitch_items(&d["streams"], login)),
        Err(e) if !has_own_twitch_keys() => Err(e),
        Err(_) => twitch_own(web, login).await,
    }
}
async fn twitch_own(web: &reqwest::Client, login: &str) -> Result<Vec<FeedItem>, String> {
    let (id, token) = twitch_token(web).await?;
    let r = web
        .get("https://api.twitch.tv/helix/streams")
        .query(&[("user_login", login)])
        .header("Client-Id", id)
        .bearer_auth(token)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| "Twitch didn't answer.".to_string())?;
    if r.status().as_u16() == 401 {
        TWITCH.lock().unwrap().2.clear();
        return Err("Twitch asked for new keys. Try again in a minute.".into());
    }
    if !r.status().is_success() {
        return Err("Twitch didn't answer.".into());
    }
    let d: Value = r.json().await.map_err(|_| "Twitch didn't answer.".to_string())?;
    Ok(twitch_items(&d["data"], login))
}
/// Twitch's live streams as alert items (the same from our site and from Twitch itself).
fn twitch_items(list: &Value, login: &str) -> Vec<FeedItem> {
    list.as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|st| FeedItem {
            id: format!("live-{}", st["id"].as_str().unwrap_or("")),
            title: format!(
                "🔴 {} is live: {}",
                st["user_name"].as_str().unwrap_or(login),
                st["title"].as_str().filter(|t| !t.is_empty()).unwrap_or("streaming now")
            ),
            url: format!("https://twitch.tv/{}", st["user_login"].as_str().unwrap_or(login)),
            author: st["game_name"]
                .as_str()
                .filter(|g| !g.is_empty())
                .or(st["user_name"].as_str())
                .unwrap_or("")
                .to_string(),
        })
        .collect()
}
async fn bluesky(web: &reqwest::Client, handle: &str) -> Result<Vec<FeedItem>, String> {
    let r = web
        .get("https://public.api.bsky.app/xrpc/app.bsky.feed.getAuthorFeed")
        .query(&[("actor", handle), ("limit", "10"), ("filter", "posts_no_replies")])
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| "Bluesky didn't answer.".to_string())?;
    if r.status().as_u16() == 400 {
        return Err("That Bluesky account doesn't exist.".into());
    }
    if !r.status().is_success() {
        return Err("Bluesky didn't answer.".into());
    }
    let d: Value = r.json().await.map_err(|_| "Bluesky didn't answer.".to_string())?;
    Ok(d["feed"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|x| {
            x["reason"].is_null()
                && x["post"]["author"]["handle"].as_str().is_some_and(|h| h.eq_ignore_ascii_case(handle))
        })
        .map(|x| {
            let uri = x["post"]["uri"].as_str().unwrap_or("").to_string();
            let h = x["post"]["author"]["handle"].as_str().unwrap_or(handle);
            let text: String = x["post"]["record"]["text"]
                .as_str()
                .filter(|t| !t.is_empty())
                .unwrap_or("New post")
                .chars()
                .take(200)
                .collect();
            FeedItem {
                url: format!("https://bsky.app/profile/{h}/post/{}", uri.rsplit('/').next().unwrap_or("")),
                id: uri,
                title: text,
                author: x["post"]["author"]["displayName"].as_str().filter(|n| !n.is_empty()).unwrap_or(h).to_string(),
            }
        })
        .collect())
}
async fn kick(web: &reqwest::Client, slug: &str) -> Result<Vec<FeedItem>, String> {
    let r = web
        .get(format!("https://kick.com/api/v2/channels/{slug}"))
        .header("User-Agent", "Mozilla/5.0 (compatible; GoodBoyBot)")
        .header("Accept", "application/json")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| "Kick didn't answer (it sometimes blocks bots; it will be tried again).".to_string())?;
    if r.status().as_u16() == 404 {
        return Err("That Kick channel doesn't exist.".into());
    }
    if !r.status().is_success() {
        return Err("Kick didn't answer (it sometimes blocks bots; it will be tried again).".into());
    }
    let d: Value = r.json().await.unwrap_or(Value::Null);
    let ls = &d["livestream"];
    if !ls["is_live"].as_bool().unwrap_or(false) {
        return Ok(Vec::new());
    }
    let user = d["user"]["username"].as_str().unwrap_or(slug);
    Ok(vec![FeedItem {
        id: format!("kick-{}", ls["id"]),
        title: format!(
            "🟢 {user} is live on Kick: {}",
            ls["session_title"].as_str().filter(|t| !t.is_empty()).unwrap_or("streaming now")
        ),
        url: format!("https://kick.com/{}", d["slug"].as_str().unwrap_or(slug)),
        author: ls["categories"][0]["name"].as_str().unwrap_or(user).to_string(),
    }])
}
/// A browser's way of asking, for sites that turn away anything else.
const BROWSER: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
async fn page(web: &reqwest::Client, url: &str, extra: &[(&str, &str)], site: &str) -> Result<(u16, String), String> {
    let mut rq = web
        .get(url)
        .header("User-Agent", BROWSER)
        .header("Accept-Language", "en-US,en;q=0.9")
        .timeout(std::time::Duration::from_secs(15));
    for (k, v) in extra {
        rq = rq.header(*k, *v);
    }
    let r = rq.send().await.map_err(|_| format!("{site} didn't answer. It will be tried again."))?;
    let status = r.status().as_u16();
    let b = r.bytes().await.map_err(|_| format!("{site} didn't answer. It will be tried again."))?;
    if b.len() > 6_000_000 {
        return Err(format!("{site} sent too much. It will be tried again."));
    }
    Ok((status, String::from_utf8_lossy(&b).into_owned()))
}
/// TikTok: the creator's latest videos, plus a live when they are live. A live check that fails doesn't stop the
/// videos from being checked.
async fn tiktok(web: &reqwest::Client, name: &str) -> Result<Vec<FeedItem>, String> {
    let (status, html) = page(web, &format!("https://www.tiktok.com/embed/@{name}"), &[], "TikTok").await?;
    if status == 404 {
        return Err("That TikTok account doesn't exist.".into());
    }
    if !(200..300).contains(&status) {
        return Err("TikTok didn't answer. It will be tried again.".into());
    }
    let mut items = gb_core::social::tiktok_videos(&html, name)?;
    let live = format!(
        "https://www.tiktok.com/api-live/user/room/?aid=1988&app_name=tiktok_web&device_platform=web_pc&sourceType=54&uniqueId={name}"
    );
    if let Ok((200, body)) = page(web, &live, &[("Accept", "application/json")], "TikTok").await {
        if let Some(item) = gb_core::social::tiktok_live(&body, name) {
            items.insert(0, item);
        }
    }
    Ok(items)
}
/// Instagram: the account's latest posts, from the answer Instagram's own web app uses.
async fn instagram(web: &reqwest::Client, name: &str) -> Result<Vec<FeedItem>, String> {
    let url = format!("https://i.instagram.com/api/v1/users/web_profile_info/?username={name}");
    let (status, body) =
        page(web, &url, &[("x-ig-app-id", "936619743392459"), ("Accept", "application/json")], "Instagram").await?;
    if status == 404 {
        return Err("That Instagram account doesn't exist.".into());
    }
    if status == 429 || status == 401 || status == 403 {
        return Err("Instagram is asking Good Boy to slow down. It will be tried again.".into());
    }
    if !(200..300).contains(&status) {
        return Err("Instagram didn't answer. It will be tried again.".into());
    }
    gb_core::social::instagram_posts(&body, name)
}
/// Where X posts are read from. X charges for its own API, so Good Boy uses FxTwitter's free public one (the same
/// people who run fxtwitter.com), with no X account or key on our side. Another service with the same answers can be
/// used by setting GOODBOY_X_SOURCE to its address.
fn x_source() -> String {
    std::env::var("GOODBOY_X_SOURCE")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| s.starts_with("https://"))
        .unwrap_or_else(|| "https://api.fxtwitter.com".into())
}
/// X: the account's latest posts. The full list is asked for first; when that fails, the list of posts with
/// pictures and videos (a separate answer that keeps working when the other one doesn't).
async fn x(web: &reqwest::Client, name: &str) -> Result<Vec<FeedItem>, String> {
    let base = x_source();
    let mut why = "X didn't answer. It will be tried again.".to_string();
    for path in ["statuses?count=20&with_replies=1", "media?count=20"] {
        let url = format!("{base}/2/profile/{name}/{path}");
        let sent = web
            .get(&url)
            .header("User-Agent", "GoodBoy (Discord bot; https://www.basicghostlabs.com/goodboy)")
            .header("Accept", "application/json")
            .timeout(std::time::Duration::from_secs(20))
            .send()
            .await;
        let Ok(r) = sent else { continue };
        let status = r.status().as_u16();
        let Ok(b) = r.bytes().await else { continue };
        if b.len() > 4_000_000 {
            continue;
        }
        let body = String::from_utf8_lossy(&b);
        if status == 404 && body.contains("NOT_FOUND") && path.starts_with("statuses") {
            return Err("That X account doesn't exist, or it has no posts.".into());
        }
        if status == 429 {
            why = "X is asking Good Boy to slow down. It will be tried again.".into();
            continue;
        }
        if !(200..300).contains(&status) {
            continue;
        }
        if status == 204 {
            return Ok(Vec::new());
        }
        match gb_core::social::x_posts(&body, name) {
            Ok(items) => return Ok(items),
            Err(e) if e.contains("doesn't exist") || e.contains("private") => return Err(e),
            Err(e) => why = e,
        }
    }
    Err(why)
}
/// A provider's items right now.
pub async fn items(web: &reqwest::Client, provider: &str, target: &str) -> Result<Vec<FeedItem>, String> {
    match provider {
        "twitch" => twitch_live(web, target).await,
        "bluesky" => bluesky(web, target).await,
        "kick" => kick(web, target).await,
        "tiktok" => tiktok(web, target).await,
        "instagram" => instagram(web, target).await,
        "x" => x(web, target).await,
        "freegames" => {
            let body = text(web, &free_games_url(target), 2_000_000).await?;
            // an empty list comes back as an object with a status message, which just means nothing is free right now
            Ok(serde_json::from_str::<Value>(&body).map(|v| free_games_items(&v)).unwrap_or_default())
        }
        p => match feed_url(p, target) {
            Some(u) => feed(web, &u).await,
            None => Err("Unknown provider.".into()),
        },
    }
}
/// Finishes what needed looking up: a YouTube @handle's channel ID; Twitch and Bluesky are checked to exist.
pub async fn resolve(web: &reqwest::Client, provider: &str, lookup: &str) -> Result<String, String> {
    match provider {
        "youtube" => {
            let html = text(web, &format!("https://www.youtube.com/{lookup}"), 6_000_000).await?;
            let find = |key: &str| {
                html.find(key)
                    .map(|i| html[i + key.len()..].chars().take(24).collect::<String>())
                    .filter(|id| id.len() == 24 && id.starts_with("UC"))
            };
            find("\"channelId\":\"")
                .or_else(|| find("channel/"))
                .ok_or_else(|| "I couldn't find that channel. Try its channel ID instead.".to_string())
        }
        "twitch" => match twitch_via_site(web, lookup, true).await {
            Ok(d) if d["missing"].as_array().is_some_and(|m| !m.is_empty()) => {
                Err("That Twitch account doesn't exist.".into())
            }
            Ok(_) => Ok(lookup.to_string()),
            // our site is down: the owner's own keys, if they have some, or the alert is kept and tried later
            Err(_) if has_own_twitch_keys() => {
                twitch_token(web).await?;
                Ok(lookup.to_string())
            }
            Err(_) => Ok(lookup.to_string()),
        },
        "bluesky" => {
            bluesky(web, lookup).await?;
            Ok(lookup.to_string())
        }
        // a name X says isn't there is refused now; X being slow is not a reason to refuse the feed
        "x" => match x(web, lookup).await {
            Err(e) if e.contains("doesn't exist") => Err(e),
            _ => Ok(lookup.to_string()),
        },
        _ => Ok(lookup.to_string()),
    }
}
/// The bot owner's Twitch keys: tried once before they are kept.
pub async fn set_twitch(web: &reqwest::Client, id: &str, secret: &str) -> Result<(), String> {
    let before = TWITCH.lock().unwrap().clone();
    *TWITCH.lock().unwrap() = (id.to_string(), secret.to_string(), String::new(), 0);
    match twitch_token(web).await {
        Ok(_) => Ok(()),
        Err(e) => {
            *TWITCH.lock().unwrap() = before;
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A stand-in for basicghostlabs.com that answers every request with `body`, and tells what was asked.
    async fn site(body: &'static str) -> (String, tokio::sync::mpsc::UnboundedReceiver<String>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut buf = vec![0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let first = String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("").to_string();
                let _ = tx.send(first);
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(reply.as_bytes()).await;
            }
        });
        (format!("http://{addr}/v1/twitch/live"), rx)
    }

    #[tokio::test]
    async fn twitch_alerts_work_through_our_site_without_owner_keys() {
        let (url, mut asked) = site(
            r#"{"streams":[{"id":"42","user_login":"shroud","user_name":"shroud","title":"Ranked","game_name":"Valorant"}],"missing":["nobody_here"]}"#,
        )
        .await;
        std::env::set_var("GOODBOY_TWITCH_VIA", &url);
        let web = reqwest::Client::new();
        assert!(!has_own_twitch_keys());
        let items = twitch_live(&web, "shroud").await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "live-42");
        assert_eq!(items[0].url, "https://twitch.tv/shroud");
        assert!(items[0].title.contains("shroud is live: Ranked"));
        assert!(asked.recv().await.unwrap().contains("logins=shroud"));
        // adding an alert for a name Twitch doesn't know is refused
        let e = resolve(&web, "twitch", "nobody_here").await.unwrap_err();
        assert!(e.contains("doesn't exist"), "{e}");
        assert!(asked.recv().await.unwrap().contains("check=1"));
        // our site down and no owner keys: a plain reason, and the alert is still kept when added
        std::env::set_var("GOODBOY_TWITCH_VIA", "http://127.0.0.1:9/v1/twitch/live");
        assert!(twitch_live(&web, "shroud").await.unwrap_err().contains("Basic Ghost Labs"));
        assert_eq!(resolve(&web, "twitch", "shroud").await.unwrap(), "shroud");
        std::env::remove_var("GOODBOY_TWITCH_VIA");
    }
}
