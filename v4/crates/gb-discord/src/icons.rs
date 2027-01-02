//! Good Boy's own icons. Each bot uploads them to its own Discord application once (Discord lets an app use its
//! own emoji in every server, with no server slots used), and the cards show them in place of standard emoji.

use std::collections::HashMap;

/// (name, picture). The names match `gb_core::card::ICONS`; Discord sees them as `gb_<name>`.
#[rustfmt::skip]
pub const SET: &[(&str, &[u8])] = &[
    ("alert", include_bytes!("../assets/emoji/alert.png")),
    ("back", include_bytes!("../assets/emoji/back.png")),
    ("bag", include_bytes!("../assets/emoji/bag.png")),
    ("bar_off", include_bytes!("../assets/emoji/bar_off.png")),
    ("bar_on", include_bytes!("../assets/emoji/bar_on.png")),
    ("bell", include_bytes!("../assets/emoji/bell.png")),
    ("bolt", include_bytes!("../assets/emoji/bolt.png")),
    ("box", include_bytes!("../assets/emoji/box.png")),
    ("bronze", include_bytes!("../assets/emoji/bronze.png")),
    ("broom", include_bytes!("../assets/emoji/broom.png")),
    ("cake", include_bytes!("../assets/emoji/cake.png")),
    ("calendar", include_bytes!("../assets/emoji/calendar.png")),
    ("card", include_bytes!("../assets/emoji/card.png")),
    ("cart", include_bytes!("../assets/emoji/cart.png")),
    ("chart", include_bytes!("../assets/emoji/chart.png")),
    ("chat", include_bytes!("../assets/emoji/chat.png")),
    ("check", include_bytes!("../assets/emoji/check.png")),
    ("clock", include_bytes!("../assets/emoji/clock.png")),
    ("coin", include_bytes!("../assets/emoji/coin.png")),
    ("cross", include_bytes!("../assets/emoji/cross.png")),
    ("crown", include_bytes!("../assets/emoji/crown.png")),
    ("dice", include_bytes!("../assets/emoji/dice.png")),
    ("down", include_bytes!("../assets/emoji/down.png")),
    ("edit", include_bytes!("../assets/emoji/edit.png")),
    ("eye", include_bytes!("../assets/emoji/eye.png")),
    ("fish", include_bytes!("../assets/emoji/fish.png")),
    ("flag", include_bytes!("../assets/emoji/flag.png")),
    ("flame", include_bytes!("../assets/emoji/flame.png")),
    ("forward", include_bytes!("../assets/emoji/forward.png")),
    ("game", include_bytes!("../assets/emoji/game.png")),
    ("gear", include_bytes!("../assets/emoji/gear.png")),
    ("gem", include_bytes!("../assets/emoji/gem.png")),
    ("gift", include_bytes!("../assets/emoji/gift.png")),
    ("gold", include_bytes!("../assets/emoji/gold.png")),
    ("hammer", include_bytes!("../assets/emoji/hammer.png")),
    ("heart", include_bytes!("../assets/emoji/heart.png")),
    ("idea", include_bytes!("../assets/emoji/idea.png")),
    ("link", include_bytes!("../assets/emoji/link.png")),
    ("list", include_bytes!("../assets/emoji/list.png")),
    ("lock", include_bytes!("../assets/emoji/lock.png")),
    ("mail", include_bytes!("../assets/emoji/mail.png")),
    ("megaphone", include_bytes!("../assets/emoji/megaphone.png")),
    ("mic", include_bytes!("../assets/emoji/mic.png")),
    ("moneybag", include_bytes!("../assets/emoji/moneybag.png")),
    ("next", include_bytes!("../assets/emoji/next.png")),
    ("note", include_bytes!("../assets/emoji/note.png")),
    ("notes", include_bytes!("../assets/emoji/notes.png")),
    ("party", include_bytes!("../assets/emoji/party.png")),
    ("pause", include_bytes!("../assets/emoji/pause.png")),
    ("paw", include_bytes!("../assets/emoji/paw.png")),
    ("people", include_bytes!("../assets/emoji/people.png")),
    ("pin", include_bytes!("../assets/emoji/pin.png")),
    ("play", include_bytes!("../assets/emoji/play.png")),
    ("plus", include_bytes!("../assets/emoji/plus.png")),
    ("prev", include_bytes!("../assets/emoji/prev.png")),
    ("repeat", include_bytes!("../assets/emoji/repeat.png")),
    ("repeat1", include_bytes!("../assets/emoji/repeat1.png")),
    ("robot", include_bytes!("../assets/emoji/robot.png")),
    ("rod", include_bytes!("../assets/emoji/rod.png")),
    ("search", include_bytes!("../assets/emoji/search.png")),
    ("shield", include_bytes!("../assets/emoji/shield.png")),
    ("shuffle", include_bytes!("../assets/emoji/shuffle.png")),
    ("silver", include_bytes!("../assets/emoji/silver.png")),
    ("sparkle", include_bytes!("../assets/emoji/sparkle.png")),
    ("star", include_bytes!("../assets/emoji/star.png")),
    ("stop", include_bytes!("../assets/emoji/stop.png")),
    ("ticket", include_bytes!("../assets/emoji/ticket.png")),
    ("tools", include_bytes!("../assets/emoji/tools.png")),
    ("trash", include_bytes!("../assets/emoji/trash.png")),
    ("trophy", include_bytes!("../assets/emoji/trophy.png")),
    ("undo", include_bytes!("../assets/emoji/undo.png")),
    ("unlock", include_bytes!("../assets/emoji/unlock.png")),
    ("up", include_bytes!("../assets/emoji/up.png")),
    ("voldown", include_bytes!("../assets/emoji/voldown.png")),
    ("volup", include_bytes!("../assets/emoji/volup.png")),
    ("wait", include_bytes!("../assets/emoji/wait.png")),
    ("warn", include_bytes!("../assets/emoji/warn.png")),
    ("wave", include_bytes!("../assets/emoji/wave.png")),
];

const API: &str = "https://discord.com/api/v10";

/// Makes sure the bot's application has every icon, then tells the cards their ids. The ids are kept in the data
/// folder with a fingerprint of the set, so a normal start asks Discord nothing. Runs on its own: the bot does not
/// wait for it, and cards keep standard emoji until it is done (or if Discord refuses).
pub async fn sync(web: reqwest::Client, token: String, app: u64, data: std::path::PathBuf) {
    let mark = fingerprint(app);
    let file = data.join("app-icons.json");
    if let Some(ids) = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .filter(|v| v["mark"].as_str() == Some(mark.as_str()))
        .and_then(|v| serde_json::from_value::<HashMap<String, String>>(v["ids"].clone()).ok())
    {
        gb_core::card::use_icons(&ids);
        return;
    }
    let auth = format!("Bot {token}");
    let url = format!("{API}/applications/{app}/emojis");
    let have: Vec<(String, String)> = match send(web.get(&url).header("Authorization", &auth)).await {
        Some(v) => v["items"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|e| Some((e["name"].as_str()?.to_string(), e["id"].as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default(),
        None => return,
    };
    let mut ids = HashMap::new();
    for (name, png) in SET {
        let full = format!("gb_{name}");
        // an older picture under the same name is replaced (the set changed since it was uploaded)
        if let Some((_, old)) = have.iter().find(|(n, _)| *n == full) {
            send(web.delete(format!("{url}/{old}")).header("Authorization", &auth)).await;
        }
        let body = serde_json::json!({ "name": full, "image": format!("data:image/png;base64,{}", base64(png)) });
        match send(web.post(&url).header("Authorization", &auth).json(&body)).await {
            Some(v) => {
                if let Some(id) = v["id"].as_str() {
                    ids.insert(name.to_string(), id.to_string());
                }
            }
            None => eprintln!("Good Boy's icon {name} could not be added to the bot's application."),
        }
    }
    gb_core::card::use_icons(&ids);
    if ids.len() == SET.len() {
        let _ = std::fs::write(&file, serde_json::json!({ "mark": mark, "ids": ids }).to_string());
    }
}

/// One request to Discord, waiting out a rate limit (up to three tries). The answer's JSON (null when empty).
async fn send(req: reqwest::RequestBuilder) -> Option<serde_json::Value> {
    for _ in 0..3 {
        let r = req.try_clone()?.send().await.ok()?;
        if r.status().as_u16() == 429 {
            let wait = r.json::<serde_json::Value>().await.ok().and_then(|v| v["retry_after"].as_f64()).unwrap_or(2.0);
            tokio::time::sleep(std::time::Duration::from_secs_f64(wait.clamp(0.1, 30.0))).await;
            continue;
        }
        if !r.status().is_success() {
            return None;
        }
        let t = r.text().await.ok()?;
        return Some(serde_json::from_str(&t).unwrap_or(serde_json::Value::Null));
    }
    None
}

/// Which set this is, for this application: changes when an icon or the list changes.
fn fingerprint(app: u64) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for (n, b) in SET {
        h.update(n.as_bytes());
        h.update(b);
    }
    let d = h.finalize();
    format!("{app}:{}", d.iter().take(8).map(|x| format!("{x:02x}")).collect::<String>())
}

fn base64(b: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(b)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_icon_the_cards_use_is_in_the_set() {
        for name in gb_core::card::icon_names() {
            assert!(super::SET.iter().any(|(n, _)| *n == name), "{name} has no picture");
        }
        assert!(super::SET.iter().all(|(_, b)| b.len() < 256 * 1024), "Discord takes emoji up to 256 KB");
    }
}
