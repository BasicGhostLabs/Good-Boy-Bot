//! Records added by hand on the dashboard (for when Good Boy was off), and pictures kept for tickets.

use gb_core::Bot;
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const NOW: i64 = 1_800_000_000_000;
const KAI: &str = "123456789012345678";
const ARI: &str = "900000000000000001";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake picture";

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    (tmp, bot)
}
fn hist(bot: &Bot, user: &str) -> Vec<serde_json::Value> {
    bot.db
        .get()
        .data_get(G, "moderation", &format!("hist:{user}"))
        .unwrap()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

#[test]
fn a_warning_added_by_hand_goes_on_the_record_marked_and_dated_when_it_happened() {
    let (_t, bot) = bot();
    let at = NOW - 3 * 86_400_000;
    let spec = json!({ "kind": "warn", "member": KAI, "member_name": "Kai", "reason": "Spam in general", "at": at });
    let entry = bot.case_by_hand(G, &spec, (Some(ARI), "Ari"), NOW).unwrap();
    assert_eq!(entry["type"], "warn");
    let list = hist(&bot, KAI);
    assert_eq!(list.len(), 1);
    let e = &list[0];
    assert_eq!(e["byHand"], true);
    assert_eq!(e["at"], at);
    assert_eq!(e["modId"], ARI);
    assert_eq!(e["targetTag"], "Kai");
    assert!(e["notes"].to_string().contains("Added by hand by Ari"), "{e}");
    // a second one gets the next case number
    let again = bot
        .case_by_hand(
            G,
            &json!({ "kind": "ban", "member": KAI, "reason": "Came back", "at": at + 1000 }),
            (Some(ARI), "Ari"),
            NOW,
        )
        .unwrap();
    assert_ne!(again["id"], entry["id"]);
    assert_eq!(hist(&bot, KAI).len(), 2);
}

#[test]
fn a_hand_added_case_needs_a_real_member_a_reason_a_kind_and_a_past_time() {
    let (_t, bot) = bot();
    let by = (Some(ARI), "Ari");
    let ok = json!({ "kind": "note", "member": KAI, "reason": "Talked to them", "at": NOW - 1000 });
    for (k, v) in [
        ("kind", json!("explode")),
        ("member", json!("kai")),
        ("member", json!("12")),
        ("reason", json!("   ")),
        ("at", json!(NOW + 86_400_000)),
        ("at", json!(5)),
    ] {
        let mut spec = ok.clone();
        spec[k] = v.clone();
        assert!(bot.case_by_hand(G, &spec, by, NOW).is_err(), "{k} = {v} should be refused");
    }
    assert!(hist(&bot, KAI).is_empty());
    assert!(bot.case_by_hand(G, &ok, by, NOW).is_ok());
}

#[test]
fn a_ticket_added_by_hand_is_closed_in_the_list_with_its_story_and_pictures() {
    let (_t, bot) = bot();
    let opened = NOW - 2 * 86_400_000;
    let spec = json!({
        "opener": KAI, "opener_name": "Kai", "kind": "report", "about": "555555555555555555", "about_name": "Troll",
        "what": "Someone posted slurs in general.", "resolution": "Banned the troll.", "opened_at": opened, "closed_at": opened + 3_600_000,
    });
    let files = vec![("proof.png".to_string(), PNG.to_vec()), ("log.txt".to_string(), b"chat log".to_vec())];
    let number = bot.ticket_by_hand(G, &spec, (Some(ARI), "Ari"), &files, NOW).unwrap();
    let rows = bot.ticket_rows(G);
    let row = rows.iter().find(|r| r["number"] == number).expect("in the list");
    assert_eq!(row["open"], false, "{row}");
    assert_eq!(row["kind"], "by-hand");
    assert_eq!(row["closed_by"]["id"], ARI, "{row}");
    let thread = bot.ticket_thread(G, number).unwrap();
    let msgs = thread["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 2, "{thread}");
    assert!(msgs[0]["text"].as_str().unwrap().contains("slurs"));
    assert!(msgs[1]["text"].as_str().unwrap().contains("Banned the troll"));
    let kept = msgs[0]["files"].as_array().unwrap();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0]["image"], true);
    assert_eq!(kept[1]["image"], false);
    // the picture can be opened from the dashboard, and is inside the saved transcript
    let stored = kept[0]["stored"].as_str().unwrap();
    let (name, bytes) = bot.ticket_file(G, number, stored).unwrap();
    assert_eq!((name.as_str(), bytes.as_slice()), ("proof.png", PNG));
    let (_, html) = bot.ticket_transcript(G, number, true).unwrap();
    assert!(html.contains("<img class=\"pic\" src=\"data:image/png;base64,"), "picture missing from the transcript");
    assert!(html.contains("log.txt"));
    // numbers keep counting
    let next = bot.ticket_by_hand(G, &spec, (Some(ARI), "Ari"), &[], NOW).unwrap();
    assert_eq!(next, number + 1);
}

#[test]
fn only_files_kept_for_that_ticket_can_be_opened() {
    let (tmp, bot) = bot();
    let spec =
        json!({ "opener": KAI, "kind": "other", "what": "Help", "resolution": "Helped", "opened_at": NOW - 1000 });
    let number = bot.ticket_by_hand(G, &spec, (None, "the owner"), &[("a.png".into(), PNG.to_vec())], NOW).unwrap();
    std::fs::write(tmp.path().join("secret.txt"), "keys").unwrap();
    for bad in ["../../../secret.txt", "../../secret.txt", "secret.txt", "", "hand-1-0-b.png"] {
        assert!(bot.ticket_file(G, number, bad).is_none(), "{bad} should not open");
    }
    // another server's ticket with the same number can't be read
    assert!(bot.ticket_file("700000000000000002", number, &format!("hand-{number}-0-a.png")).is_none());
    assert!(bot.ticket_file(G, number, &format!("hand-{number}-0-a.png")).is_some());
}

#[test]
fn a_hand_added_ticket_is_refused_without_the_basics() {
    let (_t, bot) = bot();
    let ok = json!({ "opener": KAI, "kind": "other", "what": "Help", "resolution": "Helped", "opened_at": NOW - 5000, "closed_at": NOW - 1000 });
    for (k, v) in [
        ("opener", json!("nobody")),
        ("kind", json!("nope")),
        ("what", json!("")),
        ("resolution", json!("")),
        ("opened_at", json!(NOW + 86_400_000)),
        ("closed_at", json!(NOW - 10_000)),
    ] {
        let mut spec = ok.clone();
        spec[k] = v.clone();
        assert!(bot.ticket_by_hand(G, &spec, (None, "x"), &[], NOW).is_err(), "{k} = {v} should be refused");
    }
    let eleven: Vec<(String, Vec<u8>)> = (0..11).map(|i| (format!("{i}.png"), PNG.to_vec())).collect();
    assert!(bot.ticket_by_hand(G, &ok, (None, "x"), &eleven, NOW).is_err());
    assert!(bot.ticket_rows(G).is_empty());
}
