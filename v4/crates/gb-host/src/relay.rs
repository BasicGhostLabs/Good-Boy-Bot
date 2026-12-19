//! The phone link through Basic Ghost Labs: no Tailscale, no port forwarding. The bot calls out to the relay
//! (https://<bot id>.<relay>), keeps that one connection open, and answers the dashboard requests that come down it with
//! the same web app the computer would serve itself. Nothing listens on this computer for it.
//!
//! What goes down the connection, as JSON text:
//!   relay -> bot  {"t":"req","id":1,"m":"POST","p":"/api/overview","h":[["cookie","..."]],"b":"<base64>"}
//!   bot -> relay  {"t":"res","id":1,"s":200,"h":[["content-type","application/json"]],"b":"<base64>"}
//!   relay -> bot  {"t":"signin","id":2,"user":{...},"guilds":[...]}   someone the website already signed in with Discord
//!   bot -> relay  {"t":"signin","id":2,"cookie":"gb_session=..."} or {"t":"signin","id":2,"error":"..."}
//! plus "ping" (the relay answers "pong" without waking up). A "signin" only ever comes from the relay itself: the
//! relay makes it after checking the website's one-time pass, and the computer's own web server has no way in for it.
use crate::web::{self, Web};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

/// The largest answer sent up the connection (the relay accepts 32 MB messages; base64 makes things a third bigger).
const MOST_BYTES: usize = 20 * 1024 * 1024;
/// Headers that belong to one connection and never travel through the relay.
const HOP: &[&str] = &[
    "connection",
    "keep-alive",
    "transfer-encoding",
    "upgrade",
    "te",
    "trailer",
    "proxy-connection",
    "host",
    "content-length",
];

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// What the bot signs to prove the connection is its own (the relay checks it with the key the hub knows).
pub fn proof_text(app_id: &str, at: i64) -> String {
    format!("gb-relay:{app_id}:{at}")
}

/// The relay's address to connect to, from this bot's dashboard address.
pub fn connect_url(address: &str, app_id: &str, at: i64, sig: &str) -> String {
    // plain http only for trying the relay on this computer (wrangler dev)
    let (scheme, host) = match address.strip_prefix("http://") {
        Some(h) => ("ws", h),
        None => ("wss", address.trim_start_matches("https://")),
    };
    let host = host.trim_end_matches('/');
    let enc = |s: &str| {
        s.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect::<String>()
    };
    format!("{scheme}://{host}/_gb/relay?app={app_id}&at={at}&sig={}&v={}", enc(sig), env!("CARGO_PKG_VERSION"))
}

/// Answers one message from the relay. None: nothing to send back (an unknown or broken message).
pub async fn answer(web: &Arc<Web>, text: &str) -> Option<String> {
    let m: Value = serde_json::from_str(text).ok()?;
    let id = m["id"].as_u64()?;
    match m["t"].as_str()? {
        "signin" => {
            let out = match web.sign_in_from_site(&m["user"], &m["guilds"]).await {
                Ok(cookie) => json!({ "t": "signin", "id": id, "cookie": cookie }),
                Err(e) => json!({ "t": "signin", "id": id, "error": e }),
            };
            Some(out.to_string())
        }
        "req" => {
            let (status, headers, body) = forward(web, &m).await;
            Some(json!({ "t": "res", "id": id, "s": status, "h": headers, "b": STANDARD.encode(body) }).to_string())
        }
        _ => None,
    }
}

async fn forward(web: &Arc<Web>, m: &Value) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let fail = |s: StatusCode, t: &str| {
        (s.as_u16(), vec![("content-type".to_string(), "text/plain; charset=utf-8".to_string())], t.as_bytes().to_vec())
    };
    let path = m["p"].as_str().unwrap_or("/");
    if !path.starts_with('/') {
        return fail(StatusCode::BAD_REQUEST, "Bad path.");
    }
    let body = m["b"].as_str().and_then(|b| STANDARD.decode(b).ok()).unwrap_or_default();
    let mut req = Request::builder().method(m["m"].as_str().unwrap_or("GET")).uri(path);
    for pair in m["h"].as_array().into_iter().flatten() {
        let (Some(k), Some(v)) = (pair[0].as_str(), pair[1].as_str()) else { continue };
        if HOP.contains(&k.to_ascii_lowercase().as_str()) {
            continue;
        }
        req = req.header(k, v);
    }
    let Ok(req) = req.body(Body::from(body)) else { return fail(StatusCode::BAD_REQUEST, "Bad request.") };
    let Ok(res) = web::router(web.clone()).oneshot(req).await;
    let status = res.status().as_u16();
    let headers = res
        .headers()
        .iter()
        .filter(|(k, _)| !HOP.contains(&k.as_str()))
        .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
        .collect();
    match axum::body::to_bytes(res.into_body(), MOST_BYTES).await {
        Ok(b) => (status, headers, b.to_vec()),
        Err(_) => fail(StatusCode::PAYLOAD_TOO_LARGE, "That is too big to send to a phone."),
    }
}

/// How the link is doing, for the Settings page.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Starting,
    Waiting(String),
    Online,
}

/// Keeps the bot connected to the relay until the task is stopped: reconnects after a drop, waiting longer each time
/// (2 seconds up to a minute) so a relay that is down is not hammered.
pub async fn run(
    web: Arc<Web>,
    data: std::path::PathBuf,
    app_id: String,
    report: impl Fn(State) + Send + Sync + 'static,
) {
    let mut wait = 2u64;
    loop {
        let at = now_ms();
        match gb_discord::hub::sign_with_hub_key(&data, proof_text(&app_id, at).as_bytes()) {
            None => report(State::Waiting("Joining the Good Boy hub first…".into())),
            Some(sig) => {
                let url = connect_url(&web.address, &app_id, at, &sig);
                match tokio_tungstenite::connect_async(url.as_str()).await {
                    Err(e) => report(State::Waiting(match &e {
                        tokio_tungstenite::tungstenite::Error::Http(r) if r.status() == StatusCode::FORBIDDEN => {
                            "The relay does not know this bot yet. It joins the hub when the bot starts.".into()
                        }
                        _ => "The relay could not be reached. Trying again soon.".into(),
                    })),
                    Ok((socket, _)) => {
                        report(State::Online);
                        wait = 2;
                        serve(&web, socket).await;
                        report(State::Waiting("The link dropped. Reconnecting…".into()));
                    }
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(wait)).await;
        wait = (wait * 2).min(60);
    }
}

async fn serve<S>(web: &Arc<Web>, socket: tokio_tungstenite::WebSocketStream<S>)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let (mut tx, mut rx) = socket.split();
    let (out_tx, mut out_rx) = mpsc::channel::<Message>(64);
    let writer = tokio::spawn(async move {
        while let Some(m) = out_rx.recv().await {
            if tx.send(m).await.is_err() {
                break;
            }
        }
        let _ = tx.close().await;
    });
    let mut heard = tokio::time::Instant::now();
    let mut beat = tokio::time::interval(Duration::from_secs(30));
    loop {
        tokio::select! {
            _ = beat.tick() => {
                // no word (not even a pong) for 90 seconds: the connection is dead even if it looks open
                if heard.elapsed() > Duration::from_secs(90) || out_tx.send(Message::Text("ping".into())).await.is_err() { break; }
            }
            m = rx.next() => {
                let Some(Ok(m)) = m else { break };
                heard = tokio::time::Instant::now();
                match m {
                    Message::Text(t) if t.as_str() == "pong" => {}
                    Message::Text(t) => {
                        let (web, out) = (web.clone(), out_tx.clone());
                        let t = t.to_string();
                        tokio::spawn(async move { if let Some(reply) = answer(&web, &t).await { let _ = out.send(Message::Text(reply.into())).await; } });
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
        }
    }
    drop(out_tx);
    let _ = tokio::time::timeout(Duration::from_secs(2), writer).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Desk, Folders};

    fn web(tmp: &std::path::Path) -> Arc<Web> {
        let desk = Arc::new(Desk::new(Folders { data: tmp.join("gb4"), old_app_data: Some(tmp.join("none")) }));
        desk.setup_data(false).unwrap();
        let bot = desk.bot().unwrap();
        bot.on_server("700000000000000001", "Ghost Town");
        bot.directory.set_bot_owner(Some("42".into()));
        Web::new(desk, "https://123-gb.basicghostlabs.com")
    }
    fn parse(t: &str) -> Value {
        serde_json::from_str(t).unwrap()
    }
    fn body(v: &Value) -> String {
        String::from_utf8(STANDARD.decode(v["b"].as_str().unwrap()).unwrap()).unwrap()
    }

    #[tokio::test]
    async fn requests_down_the_link_get_the_same_answers_the_computer_would_give() {
        let tmp = tempfile::tempdir().unwrap();
        let w = web(tmp.path());
        // the page itself
        let r = parse(&answer(&w, r#"{"t":"req","id":1,"m":"GET","p":"/","h":[],"b":""}"#).await.unwrap());
        assert_eq!((r["t"].as_str(), r["id"].as_u64(), r["s"].as_u64()), (Some("res"), Some(1), Some(200)));
        assert!(body(&r).contains("gb-web"));
        assert!(
            r["h"].as_array().unwrap().iter().any(|h| h[0] == "content-security-policy"),
            "the tight headers come along"
        );
        // nobody signed in yet
        let r = parse(&answer(&w, r#"{"t":"req","id":2,"m":"GET","p":"/auth/me","h":[],"b":""}"#).await.unwrap());
        assert_eq!(r["s"], 401);
        // the API still wants its own header, so another site cannot ask through the link either
        let r = parse(&answer(&w, &json!({ "t": "req", "id": 3, "m": "POST", "p": "/api/overview", "h": [["content-type", "application/json"]], "b": STANDARD.encode("{}") }).to_string()).await.unwrap());
        assert_eq!(r["s"], 403);
        // rubbish is ignored
        assert!(answer(&w, "not json").await.is_none());
        assert!(answer(&w, r#"{"t":"other","id":4}"#).await.is_none());
        let r =
            parse(&answer(&w, r#"{"t":"req","id":5,"m":"GET","p":"http://elsewhere/","h":[],"b":""}"#).await.unwrap());
        assert_eq!(r["s"], 400);
    }

    #[tokio::test]
    async fn someone_the_website_signed_in_gets_a_session_only_if_they_may_manage() {
        let tmp = tempfile::tempdir().unwrap();
        let w = web(tmp.path());
        // a server manager: a cookie that then works for the API
        let r = parse(&answer(&w, &json!({ "t": "signin", "id": 9, "user": { "id": "7", "global_name": "Kai" }, "guilds": [{ "id": "700000000000000001", "owner": false, "permissions": "32" }] }).to_string()).await.unwrap());
        let cookie = r["cookie"].as_str().unwrap();
        assert!(cookie.starts_with("gb_session=") && cookie.contains("HttpOnly") && cookie.contains("Secure"));
        let value = cookie.split(';').next().unwrap();
        let r = parse(
            &answer(
                &w,
                &json!({ "t": "req", "id": 10, "m": "GET", "p": "/auth/me", "h": [["cookie", value]], "b": "" })
                    .to_string(),
            )
            .await
            .unwrap(),
        );
        assert_eq!(r["s"], 200);
        assert!(body(&r).contains("Kai"));
        // a plain member: no
        let r = parse(&answer(&w, &json!({ "t": "signin", "id": 11, "user": { "id": "8" }, "guilds": [{ "id": "700000000000000001", "owner": false, "permissions": "0" }] }).to_string()).await.unwrap());
        assert!(r["error"].is_string() && r["cookie"].is_null());
        // the owner: yes, with no servers needed
        let r = parse(
            &answer(&w, &json!({ "t": "signin", "id": 12, "user": { "id": "42" }, "guilds": [] }).to_string())
                .await
                .unwrap(),
        );
        assert!(r["cookie"].is_string());
    }
    #[test]
    fn the_connect_address_carries_the_proof_and_is_safe_to_put_in_a_url() {
        let u = connect_url("https://123-gb.basicghostlabs.com/", "123", 99, "a+b/c=");
        assert_eq!(
            u,
            format!(
                "wss://123-gb.basicghostlabs.com/_gb/relay?app=123&at=99&sig=a%2Bb%2Fc%3D&v={}",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert_eq!(proof_text("123", 99), "gb-relay:123:99");
    }

    /// Runs against a relay on this computer: `wrangler dev` in the site's relay folder, with GB_RELAY_TEST=<folder with
    /// hub-key.json> and a hosts entry for 765432109876543210.relay.test. `cargo test -p gb-host relay_end -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn relay_end_to_end_on_this_computer() {
        let keys = std::path::PathBuf::from(std::env::var("GB_RELAY_TEST").expect("GB_RELAY_TEST"));
        let tmp = tempfile::tempdir().unwrap();
        let desk =
            Arc::new(Desk::new(Folders { data: tmp.path().join("gb4"), old_app_data: Some(tmp.path().join("none")) }));
        desk.setup_data(false).unwrap();
        let bot = desk.bot().unwrap();
        bot.on_server("700000000000000001", "Ghost Town");
        bot.directory.set_bot_owner(Some("42".into()));
        let base = "http://765432109876543210.relay.test:8787";
        let w = Web::new(desk, base);
        let states = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = states.clone();
        tokio::spawn(run(w, keys, "765432109876543210".into(), move |s| seen.lock().unwrap().push(s)));
        for _ in 0..50 {
            if states.lock().unwrap().contains(&State::Online) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(states.lock().unwrap().contains(&State::Online), "connected: {:?}", states.lock().unwrap());
        let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap();
        let page = http.get(format!("{base}/")).send().await.unwrap();
        assert_eq!(page.status(), 200);
        assert!(page.headers().get("content-security-policy").is_some());
        assert!(page.text().await.unwrap().contains("gb-web"));
        let font = http.get(format!("{base}/fonts/Figtree-400.ttf")).send().await.unwrap();
        assert_eq!(font.status(), 200);
        assert!(font.bytes().await.unwrap().len() > 1000, "binary files come through whole");
        assert_eq!(http.get(format!("{base}/auth/me")).send().await.unwrap().status(), 401);
        let login = http.get(format!("{base}/auth/login")).send().await.unwrap();
        assert!(login.headers()["location"]
            .to_str()
            .unwrap()
            .starts_with("https://hub.test/go?app=765432109876543210"));
        // the pass the test put in the relay's storage signs the owner in
        let signin = http.get(format!("{base}/_gb/signin?t={}", "d".repeat(48))).send().await.unwrap();
        assert_eq!(signin.status(), 302, "{:?}", signin.text().await);
        let cookie = signin.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_string();
        let me = http.get(format!("{base}/auth/me")).header("cookie", &cookie).send().await.unwrap();
        assert_eq!(me.status(), 200);
        let api = http
            .post(format!("{base}/api/servers"))
            .header("cookie", &cookie)
            .header("x-gb", "1")
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(api.status(), 200);
        assert!(api.text().await.unwrap().contains("Ghost Town"));
    }
}
