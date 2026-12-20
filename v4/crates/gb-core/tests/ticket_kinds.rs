//! The ticket button editor on the dashboard's Panels page: each server sets up its own kinds of ticket, turns
//! built-in ones off, orders them and changes the report reasons, and the arcade panel can be posted from there too.
use gb_core::{Action, Bot};
use serde_json::json;

const G: &str = "700000000000000001";

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(gb_data::Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    (tmp, bot)
}
fn ids(bot: &Bot) -> Vec<String> {
    bot.ticket_kinds(G)["kinds"].as_array().unwrap().iter().map(|k| k["id"].as_str().unwrap().to_string()).collect()
}
fn kind(bot: &Bot, id: &str) -> serde_json::Value {
    bot.ticket_kinds(G)["kinds"].as_array().unwrap().iter().find(|k| k["id"] == id).cloned().unwrap()
}

#[test]
fn a_server_adds_its_own_kind_of_ticket_with_questions_and_can_remove_it() {
    let (_t, bot) = bot();
    let before = ids(&bot).len();
    bot.ticket_kinds_change(G, &json!({ "op": "save", "label": "Staff application", "emoji": "📝", "color": "green", "questions": ["How old are you?", "Why do you want to help?", ""] })).unwrap();
    let k = kind(&bot, "staff-application");
    assert_eq!(
        (k["label"].as_str(), k["color"].as_str(), k["own"].as_bool(), k["on"].as_bool()),
        (Some("Staff application"), Some("green"), Some(true), Some(true))
    );
    assert_eq!(k["questions"].as_array().unwrap().len(), 2, "empty questions are dropped");
    assert_eq!(ids(&bot).len(), before + 1);
    assert!(
        bot.ticket_kinds_change(G, &json!({ "op": "save", "label": "Staff application" })).is_err(),
        "no two with the same name"
    );
    bot.ticket_kinds_change(G, &json!({ "op": "save", "id": "staff-application", "label": "Join the team", "color": "blue", "questions": ["Your time zone?"] })).unwrap();
    assert_eq!(kind(&bot, "staff-application")["label"], "Join the team");
    assert!(
        bot.ticket_kinds_change(G, &json!({ "op": "delete", "id": "report" })).is_err(),
        "built-in ones are turned off, not removed"
    );
    bot.ticket_kinds_change(G, &json!({ "op": "delete", "id": "staff-application" })).unwrap();
    assert_eq!(ids(&bot).len(), before);
}

#[test]
fn built_in_kinds_turn_off_and_move_but_one_always_stays_on() {
    let (_t, bot) = bot();
    let all = ids(&bot);
    bot.ticket_kinds_change(G, &json!({ "op": "move", "id": all[1], "dir": -1 })).unwrap();
    assert_eq!(ids(&bot)[0], all[1]);
    for id in &all[1..] {
        bot.ticket_kinds_change(G, &json!({ "op": "toggle", "id": id })).unwrap();
    }
    assert!(bot.ticket_kinds_change(G, &json!({ "op": "toggle", "id": all[0] })).is_err(), "the last one on stays on");
    bot.ticket_kinds_change(G, &json!({ "op": "reset" })).unwrap();
    assert!(bot.ticket_kinds(G)["kinds"].as_array().unwrap().iter().all(|k| k["on"] == true));
    assert_eq!(ids(&bot), all);
}

#[test]
fn report_reasons_and_the_panel_style_are_kept() {
    let (_t, bot) = bot();
    bot.ticket_kinds_change(G, &json!({ "op": "reasons", "list": ["Spam", " ", "Rude"] })).unwrap();
    assert_eq!(bot.ticket_kinds(G)["reasons"], json!(["Spam", "Rude"]));
    bot.ticket_kinds_change(G, &json!({ "op": "menu", "menu": false })).unwrap();
    assert_eq!(bot.ticket_kinds(G)["menu"], false);
    assert!(bot.ticket_kinds_change(G, &json!({ "op": "explode" })).is_err());
}

#[test]
fn the_arcade_panel_can_be_posted_from_the_dashboard() {
    let (_t, bot) = bot();
    bot.set_module(G, "games", true, 0).unwrap();
    bot.set_module(G, "economy", true, 0).unwrap();
    let out = bot.panel_from_dashboard(G, "games", "900", None, None, true, 0).unwrap();
    assert!(
        out.iter().any(|a| matches!(a, Action::Post { channel, note, .. } if channel == "900" && note.contains("pin"))),
        "{out:?}"
    );
    bot.set_module(G, "economy", false, 0).unwrap();
    assert!(bot.panel_from_dashboard(G, "games", "900", None, None, false, 0).is_err(), "needs Economy");
}
