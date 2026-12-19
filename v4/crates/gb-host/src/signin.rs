//! "Sign in with Discord" for the phone and web dashboard: the parts that talk to Discord about the bot's application, and
//! the check the app runs so the owner finds out a sign-in problem in Settings instead of on a phone.
//!
//! Two things have to match for Discord to accept a sign-in: the client secret must belong to the bot's application, and the
//! address people open (followed by /auth/callback) must be listed under Redirects on the application's OAuth2 page. Older
//! bots have an application id that is not the bot's own user id, so the id is always asked of Discord, never guessed.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const API: &str = "https://discord.com/api/v10";

/// What Discord says about the bot's application.
#[derive(Debug, Clone, PartialEq)]
pub struct AppInfo {
    pub id: String,
    pub redirects: Vec<String>,
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).build().unwrap_or_default()
}

/// The bot's application: its id (what sign-in needs) and its listed redirects. Asked with the bot token.
pub async fn app_info(base: &str, token: &str) -> Result<AppInfo, String> {
    let r = client()
        .get(format!("{base}/applications/@me"))
        .header("Authorization", format!("Bot {token}"))
        .send()
        .await
        .map_err(|_| "Discord could not be reached.".to_string())?;
    if r.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("Discord did not accept the bot token.".into());
    }
    if !r.status().is_success() {
        return Err(format!("Discord did not say which application this bot belongs to ({}).", r.status()));
    }
    let v: Value = r.json().await.map_err(|_| "Discord's answer was not understood.".to_string())?;
    let id = v["id"]
        .as_str()
        .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .ok_or("Discord did not give the application id.")?
        .to_string();
    let redirects = v["redirect_uris"]
        .as_array()
        .map(|l| l.iter().filter_map(|u| u.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    Ok(AppInfo { id, redirects })
}

/// Does the client secret belong to this application? Asks Discord for an app-only token (nothing is kept): Discord checks
/// the id and secret first, so "invalid_client" means they do not match and any other answer means they do.
/// None: Discord could not be asked right now.
pub async fn secret_matches(base: &str, app_id: &str, secret: &str) -> Option<bool> {
    let r = client()
        .post(format!("{base}/oauth2/token"))
        .basic_auth(app_id, Some(secret))
        .form(&[("grant_type", "client_credentials"), ("scope", "identify")])
        .send()
        .await
        .ok()?;
    if r.status().is_success() {
        return Some(true);
    }
    let status = r.status();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if v["error"] == "invalid_client" || status == reqwest::StatusCode::UNAUTHORIZED {
        return Some(false);
    }
    if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return None;
    }
    Some(true)
}

/// The redirect sign-in uses for this address.
pub fn redirect_for(address: &str) -> String {
    format!("{}/auth/callback", address.trim_end_matches('/'))
}

/// One problem with sign-in, in words the owner can act on.
fn problem(id: &str, text: &str) -> Value {
    json!({ "id": id, "text": text })
}

/// Everything that stops people signing in, checked with Discord. Shown in Settings > Phone and web.
pub async fn check(base: &str, token: Option<String>, secret: Option<String>, address: &str) -> Value {
    let mut problems = Vec::new();
    let redirect = if address.is_empty() { String::new() } else { redirect_for(address) };
    if address.is_empty() {
        problems.push(problem("address", "Write the link people will open first."));
    }
    let Some(token) = token else {
        problems.push(problem("token", "Add the bot token first."));
        return json!({ "ok": false, "problems": problems, "redirect": redirect });
    };
    let app = match app_info(base, &token).await {
        Ok(a) => a,
        Err(e) => {
            problems.push(problem("app", &e));
            return json!({ "ok": false, "problems": problems, "redirect": redirect, "unsure": true });
        }
    };
    let mut unsure = false;
    match secret {
        None => problems.push(problem("secret", "Add the client secret (Settings, above). Sign-in cannot work without it.")),
        Some(s) => match secret_matches(base, &app.id, &s).await {
            Some(true) => {}
            Some(false) => problems.push(problem("secret", "Discord does not accept the saved client secret. It was probably reset, or it belongs to another application. On the Discord Developer Portal open this bot, then OAuth2, press Reset Secret, and paste the new one under Client secret above.")),
            None => unsure = true,
        },
    }
    if !redirect.is_empty() && !app.redirects.iter().any(|r| r.trim_end_matches('/') == redirect) {
        problems.push(problem("redirect", &format!("Discord does not list {redirect} as a redirect. On the Discord Developer Portal open this bot, then OAuth2, add it under Redirects and press Save Changes.")));
    }
    json!({ "ok": problems.is_empty() && !unsure, "problems": problems, "redirect": redirect, "app_id": app.id, "unsure": unsure })
}

// The sign-in "state": proves the answer from Discord belongs to a sign-in this program started. It is signed instead
// of remembered, so a sign-in still finishes when the program restarted in between or the phone opened it in another tab.
fn hmac(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let (mut ipad, mut opad) = ([0x36u8; 64], [0x5cu8; 64]);
    for i in 0..64 {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let inner = Sha256::new().chain_update(ipad).chain_update(msg).finalize();
    Sha256::new().chain_update(opad).chain_update(inner).finalize().into()
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// How long a sign-in may take, from pressing Sign in to coming back from Discord.
pub const STATE_MS: i64 = 15 * 60_000;

/// A new state, good for STATE_MS.
pub fn make_state(key: &[u8], now: i64, nonce: &str) -> String {
    let body = format!("{}.{nonce}", now + STATE_MS);
    format!("{body}.{}", hex(&hmac(key, body.as_bytes())))
}

/// Why a state was not accepted.
#[derive(Debug, PartialEq)]
pub enum StateError {
    Expired,
    Forged,
}

/// Checks a state: made here, with this key, and not too old.
pub fn check_state(key: &[u8], state: &str, now: i64) -> Result<(), StateError> {
    let mut parts = state.rsplitn(2, '.');
    let (Some(sig), Some(body)) = (parts.next(), parts.next()) else { return Err(StateError::Forged) };
    let want = hex(&hmac(key, body.as_bytes()));
    // compare without stopping at the first difference
    if sig.len() != want.len() || sig.bytes().zip(want.bytes()).fold(0u8, |a, (x, y)| a | (x ^ y)) != 0 {
        return Err(StateError::Forged);
    }
    let until: i64 = body.split('.').next().and_then(|t| t.parse().ok()).ok_or(StateError::Forged)?;
    if until < now {
        return Err(StateError::Expired);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::{get, post};
    use axum::{Json, Router};

    #[test]
    fn hmac_matches_the_standard() {
        // RFC 4231 test case 2
        assert_eq!(
            hex(&hmac(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn a_state_is_only_good_here_and_for_a_while() {
        let key = b"0123456789abcdef0123456789abcdef";
        let s = make_state(key, 1_000, "abc");
        assert_eq!(check_state(key, &s, 1_000), Ok(()));
        assert_eq!(check_state(key, &s, 1_000 + STATE_MS - 1), Ok(()));
        assert_eq!(check_state(key, &s, 1_000 + STATE_MS + 1), Err(StateError::Expired));
        assert_eq!(check_state(b"another key, another program....", &s, 1_000), Err(StateError::Forged));
        let changed = s.replacen("abc", "abd", 1);
        assert_eq!(check_state(key, &changed, 1_000), Err(StateError::Forged));
        assert_eq!(check_state(key, "nonsense", 1_000), Err(StateError::Forged));
        assert_eq!(check_state(key, "", 1_000), Err(StateError::Forged));
    }

    /// A pretend Discord: the application 111 (the bot user is 222, like an older bot), secret "right", one redirect.
    async fn discord() -> String {
        let app = Router::new()
            .route("/applications/@me", get(|h: axum::http::HeaderMap| async move {
                if h.get("authorization").and_then(|v| v.to_str().ok()) != Some("Bot good-token") { return (axum::http::StatusCode::UNAUTHORIZED, Json(json!({ "message": "401: Unauthorized" }))); }
                (axum::http::StatusCode::OK, Json(json!({ "id": "111", "bot": { "id": "222" }, "redirect_uris": ["https://dash.example.com/auth/callback"] })))
            }))
            .route("/oauth2/token", post(|h: axum::http::HeaderMap| async move {
                use base64::Engine as _;
                let auth = h.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Basic ")).and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()).map(|b| String::from_utf8_lossy(&b).to_string());
                if auth.as_deref() == Some("111:right") { (axum::http::StatusCode::OK, Json(json!({ "access_token": "x", "token_type": "Bearer" }))) }
                else { (axum::http::StatusCode::UNAUTHORIZED, Json(json!({ "error": "invalid_client" }))) }
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        base
    }

    #[tokio::test]
    async fn the_application_id_comes_from_discord_not_from_the_bot_user() {
        let base = discord().await;
        let app = app_info(&base, "good-token").await.unwrap();
        assert_eq!(app.id, "111");
        assert_eq!(app.redirects, vec!["https://dash.example.com/auth/callback".to_string()]);
        assert!(app_info(&base, "bad-token").await.is_err());
    }

    #[tokio::test]
    async fn a_secret_from_another_application_is_caught() {
        let base = discord().await;
        assert_eq!(secret_matches(&base, "111", "right").await, Some(true));
        assert_eq!(secret_matches(&base, "111", "wrong").await, Some(false));
        assert_eq!(
            secret_matches(&base, "222", "right").await,
            Some(false),
            "the bot user's id is not the application id"
        );
    }

    #[tokio::test]
    async fn the_check_names_every_problem_in_plain_words() {
        let base = discord().await;
        let good = check(&base, Some("good-token".into()), Some("right".into()), "https://dash.example.com/").await;
        assert_eq!(good["ok"], true, "{good}");
        let bad = check(&base, Some("good-token".into()), Some("wrong".into()), "https://other.example.com").await;
        assert_eq!(bad["ok"], false);
        let ids: Vec<&str> = bad["problems"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["secret", "redirect"]);
        assert!(bad["problems"][1]["text"].as_str().unwrap().contains("https://other.example.com/auth/callback"));
        let none = check(&base, None, None, "").await;
        assert_eq!(none["ok"], false);
    }
}
