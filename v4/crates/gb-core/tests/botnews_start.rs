//! Bot news when the bot starts on a new version: the admin channel hears about it, including when bot news was set
//! up since the last start, or when only the channel was picked on the dashboard.
use gb_core::{Action, Bot};

const G: &str = "700000000000000001";
const ADMIN: &str = "800000000000000001";

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(gb_data::Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    (tmp, bot)
}
fn admin_posts(out: &[(String, Action)]) -> Vec<String> {
    out.iter()
        .filter_map(|(_, a)| match a {
            Action::Send { channel, card, .. } if channel == ADMIN => card.title.clone(),
            _ => None,
        })
        .collect()
}
/// The first admin post's title for this build's update ("Good Boy 4.5.0: The New Year's Update").
fn this_version() -> String {
    use gb_core::botnews::*;
    let (v, body) = sections(CHANGELOG).into_iter().find(|(v, _)| v == VERSION).unwrap();
    admin_update(&v, &body, "4.0.0")[0].title.clone().unwrap()
}
/// A first admin post for some update (not a continued one).
fn is_update_title(t: &str) -> bool {
    t.strip_prefix("Good Boy ").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())) && !t.contains("continued")
}

#[test]
fn an_update_is_posted_to_the_admin_channel() {
    let (_t, bot) = bot();
    bot.set_module(G, "botnews", true, 0).unwrap();
    bot.settings.set(G, "botnews", "adminChannel", &serde_json::json!(ADMIN)).unwrap();
    bot.db.get().data_set(G, "botnews", "lastVersion", &serde_json::json!("4.0.1")).unwrap();
    let posts = admin_posts(&bot.on_started(1));
    assert!(posts.contains(&this_version()), "{posts:?}");
    assert!(admin_posts(&bot.on_started(2)).is_empty(), "never twice");
}

#[test]
fn set_up_since_the_last_start_still_hears_about_this_version() {
    // 4.1.0: bot news was turned on and its channel picked while the bot ran, so the next start had nothing
    // remembered and only took note of the version, and nothing was posted
    let (_t, bot) = bot();
    bot.set_module(G, "botnews", true, 0).unwrap();
    bot.settings.set(G, "botnews", "adminChannel", &serde_json::json!(ADMIN)).unwrap();
    let posts = admin_posts(&bot.on_started(1));
    assert_eq!(
        posts.iter().filter(|t| is_update_title(t)).collect::<Vec<_>>(),
        vec![&this_version()],
        "only this version's notes, not every old one"
    );
    let members = gb_core::botnews::sections(gb_core::botnews::CHANGELOG)
        .into_iter()
        .find(|(v, _)| v == gb_core::botnews::VERSION)
        .is_some_and(|(_, b)| b.contains("<!-- members -->"));
    let draft = posts.iter().any(|t| t.starts_with("Draft for the announcements channel"));
    assert_eq!(
        draft, members,
        "a members draft waits in the admin channel only when the version has news for members: {posts:?}"
    );
}

#[test]
fn a_channel_picked_on_the_dashboard_is_enough() {
    let (_t, bot) = bot();
    bot.settings.set(G, "botnews", "adminChannel", &serde_json::json!(ADMIN)).unwrap();
    assert_eq!(admin_posts(&bot.on_started(1)).first(), Some(&this_version()));
    // switched off on purpose: nothing
    let (_t2, off) = self::bot();
    off.settings.set(G, "botnews", "adminChannel", &serde_json::json!(ADMIN)).unwrap();
    off.set_module(G, "botnews", false, 0).unwrap();
    assert!(admin_posts(&off.on_started(1)).is_empty());
}

#[test]
fn nothing_set_up_only_remembers() {
    let (_t, bot) = bot();
    bot.set_module(G, "botnews", true, 0).unwrap();
    assert!(bot.on_started(1).is_empty());
    assert_eq!(
        bot.db.get().data_get(G, "botnews", "lastVersion").unwrap(),
        Some(serde_json::json!(gb_core::botnews::VERSION))
    );
}
