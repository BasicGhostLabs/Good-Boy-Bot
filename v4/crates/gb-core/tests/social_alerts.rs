//! Social alerts: TikTok, Instagram and X accounts are followed like any feed, and each new video, live or post is
//! posted once.

use gb_core::integrations::resolve_local;
use gb_core::social::{instagram_posts, tiktok_live, tiktok_videos, x_posts};
use gb_core::{Action, Bot};
use gb_data::Store;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

fn embed(ids: &[&str]) -> String {
    let list: Vec<String> = ids.iter().map(|i| format!(r#"{{"id":"{i}","desc":"Video {i}"}}"#)).collect();
    format!(
        r#"<script id="__FRONTITY_CONNECT_STATE__" type="application/json">{{"source":{{"data":{{"/embed/@chef":{{"userInfo":{{"nickname":"Chef Max"}},"videoList":[{}]}}}}}}}}</script>"#,
        list.join(",")
    )
}
fn posted(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::SendText { channel, text, .. } if channel == CH => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn accounts_are_named_any_way_members_type_them() {
    assert_eq!(resolve_local("tiktok", "https://www.tiktok.com/@Chef/video/1").unwrap_err(), "@lookup:chef");
    assert_eq!(resolve_local("instagram", "@nasa").unwrap_err(), "@lookup:nasa");
    assert!(!resolve_local("tiktok", "two words").unwrap_err().starts_with("@lookup:"));
}

#[test]
fn new_tiktok_videos_and_lives_are_posted_once() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.db.get().set_module_enabled(G, "integrations", true).unwrap();
    let old = "7440000000000000001";
    let card = bot.feed_added(G, "tiktok", "chef", CH, None, "1", tiktok_videos(&embed(&[old]), "chef"), NOW);
    assert!(card.lines.join(" ").contains("Following **tiktok** `chef`"));
    let key = "sub:1";
    // nothing new: nothing posted
    assert!(posted(&bot.feed_polled(G, key, tiktok_videos(&embed(&[old]), "chef"), NOW + 1)).is_empty());
    // a new video and a live
    let new = "7451234567890123456";
    let mut items = tiktok_videos(&embed(&[new, old]), "chef").unwrap();
    let live = r#"{"data":{"user":{"roomId":"555","status":2,"nickname":"Chef Max"},"liveRoom":{"title":"Dinner","status":2}}}"#;
    items.insert(0, tiktok_live(live, "chef").unwrap());
    let out = posted(&bot.feed_polled(G, key, Ok(items.clone()), NOW + 2));
    assert_eq!(out.len(), 2);
    assert!(out.iter().any(|t| t.contains("Chef Max posted a new TikTok: Video 7451234567890123456")
        && t.contains("https://www.tiktok.com/@chef/video/7451234567890123456")));
    assert!(out.iter().any(|t| t.contains("🔴 Chef Max is live on TikTok: Dinner")));
    // the same again: nothing twice
    assert!(posted(&bot.feed_polled(G, key, Ok(items), NOW + 3)).is_empty());
    // a failed check posts nothing
    assert!(posted(&bot.feed_polled(G, key, Err("TikTok didn't answer.".into()), NOW + 4)).is_empty());
}

#[test]
fn instagram_posts_become_items() {
    let body = r#"{"data":{"user":{"full_name":"NASA","edge_owner_to_timeline_media":{"edges":[{"node":{"shortcode":"X1","is_video":false}}]}}}}"#;
    let items = instagram_posts(body, "nasa").unwrap();
    assert_eq!(items[0].url, "https://www.instagram.com/p/X1/");
}

fn notices(actions: &[Action]) -> Vec<(String, String)> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::Send { channel, card, .. } => {
                Some((channel.clone(), format!("{} {}", card.title.clone().unwrap_or_default(), card.lines.join(" "))))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn x_posts_are_followed_and_staff_hear_when_x_stops_answering() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.db.get().set_module_enabled(G, "integrations", true).unwrap();
    assert_eq!(resolve_local("x", "https://x.com/NASA/status/1").unwrap_err(), "@lookup:nasa");
    assert!(!resolve_local("x", "https://x.com/home").unwrap_err().starts_with("@lookup:"));
    let page = |ids: &[(&str, bool)]| {
        let list: Vec<String> = ids
            .iter()
            .map(|(i, video)| {
                let media = if *video { r#","media":{"videos":[{"type":"video"}]}"# } else { "" };
                format!(r#"{{"id":"{i}","text":"Post {i}","author":{{"screen_name":"NASA","name":"NASA"}}{media}}}"#)
            })
            .collect();
        x_posts(&format!(r#"{{"code":200,"results":[{}]}}"#, list.join(",")), "nasa")
    };
    bot.feed_added(G, "x", "nasa", CH, None, "1", page(&[("100", false)]), NOW);
    let key = "sub:1";
    let out = posted(&bot.feed_polled(G, key, page(&[("102", true), ("101", false), ("100", false)]), NOW + 1));
    assert_eq!(out.len(), 2);
    assert!(out[0].contains("https://x.com/NASA/status/101"), "{out:?}");
    assert!(out[1].contains("https://vxtwitter.com/NASA/status/102"), "{out:?}");

    // X stops answering: nothing for a while, then staff are told once, in the staff alerts log when there is one
    bot.settings.set(G, "moderation", "logToAlerts", &serde_json::json!("900000000000000001")).unwrap();
    let mut told = Vec::new();
    for i in 0..40 {
        told.extend(notices(&bot.feed_polled(
            G,
            key,
            Err("X didn't answer. It will be tried again.".into()),
            NOW + 10 + i,
        )));
    }
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, "900000000000000001");
    assert!(told[0].1.contains("stopped working") && told[0].1.contains("X hasn't answered"), "{told:?}");
    // the feed is kept, not quietly removed, and staff hear when it works again
    let back = notices(&bot.feed_polled(G, key, page(&[("102", true)]), NOW + 100));
    assert_eq!(back.len(), 1);
    assert!(back[0].1.contains("working again"));
}

#[test]
fn the_dashboard_lists_changes_pauses_tests_and_removes_alerts() {
    use gb_core::integrations::FeedItem;
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.db.get().set_module_enabled(G, "integrations", true).unwrap();
    let item = |id: &str| FeedItem {
        id: id.into(),
        title: format!("Video {id}"),
        url: format!("https://y.t/{id}"),
        author: "Chef".into(),
    };
    bot.feed_added(G, "youtube", "UCabc", CH, None, "1", Ok(vec![item("a")]), NOW);
    let v = bot.feeds_view(G);
    assert_eq!(v["on"], true);
    assert_eq!(v["feeds"].as_array().unwrap().len(), 1);
    assert_eq!(v["feeds"][0]["provider"], "youtube");
    assert!(v["kinds"].as_array().unwrap().iter().any(|k| k["id"] == "twitch" && k["label"] == "Twitch live alerts"));

    // a new channel and a role ping in the message
    let other = "800000000000000002";
    bot.feed_change(G, 1, Some(other), Some("<@&900> {title} {url}"), None).unwrap();
    let out = bot.feed_polled(G, "sub:1", Ok(vec![item("b"), item("a")]), NOW + 1);
    assert!(out.iter().any(|a| matches!(a, Action::SendText { channel, text, .. } if channel == other && text == "<@&900> Video b https://y.t/b")));
    assert!(bot.feed_change(G, 1, Some("not a channel"), None, None).is_err());

    // paused alerts are not checked
    bot.feed_change(G, 1, None, None, Some(true)).unwrap();
    assert_eq!(bot.feeds_view(G)["feeds"][0]["paused"], true);
    assert!(bot.integrations_due(G, NOW + 86_400_000).is_empty());
    bot.feed_change(G, 1, None, None, Some(false)).unwrap();
    assert!(!bot.integrations_due(G, NOW + 86_400_000).is_empty());

    // a test with nothing new posts the newest item once, then normal checks post nothing
    assert!(matches!(bot.feed_test(G, 1, NOW + 2).unwrap()[0], Action::Fetch(_)));
    let out = bot.feed_polled(G, "sub:1", Ok(vec![item("b"), item("a")]), NOW + 3);
    assert!(out.iter().any(|a| matches!(a, Action::SendText { text, .. } if text.contains("Video b"))));
    assert!(bot
        .feed_polled(G, "sub:1", Ok(vec![item("b"), item("a")]), NOW + 4)
        .iter()
        .all(|a| !matches!(a, Action::SendText { .. })));

    bot.feed_remove(G, 1).unwrap();
    assert!(bot.feeds_view(G)["feeds"].as_array().unwrap().is_empty());
    assert!(bot.feed_remove(G, 1).is_err());
}
