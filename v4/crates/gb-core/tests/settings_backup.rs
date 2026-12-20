//! Settings history with undo, and settings files (download and load).

use gb_core::perms::ADMINISTRATOR;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, Member, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const OTHER: &str = "700000000000000002";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

fn text(a: &Action) -> String {
    let (Action::Reply { card } | Action::Update { card }) = a else { panic!("not a card: {a:?}") };
    card.to_discord().unwrap().to_string()
}

#[test]
fn history_undo_and_settings_files() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.on_server(OTHER, "Elsewhere");
    bot.db.get().set_module_enabled(G, "backup", true).unwrap();
    let admin =
        Member { id: "900000000000000001".into(), name: "Ada".into(), perms: ADMINISTRATOR, ..Default::default() };
    let run = |guild: &str, sub: &str| {
        bot.on_command(
            &CommandEvent {
                guild: guild.into(),
                place: Place::channel(CH),
                member: admin.clone(),
                name: "backup".into(),
                sub: Some(sub.into()),
                at_ms: NOW,
                from_form: true,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };

    bot.settings.set_by(G, "counting", "maxSaves", &json!(5), Some(&admin.id), NOW).unwrap();
    bot.settings.set_by(G, "counting", "maxSaves", &json!(7), Some(&admin.id), NOW + 1).unwrap();
    bot.settings
        .set_by(G, "moderation", "logChannel", &json!("800000000000000099"), Some("dashboard"), NOW + 2)
        .unwrap();
    let hist = text(&run(G, "history")[0]);
    assert!(hist.contains("Mod log channel") && hist.contains("5 → 7"), "{hist}");

    // the settings file, then loaded into another server: the channel is left out there
    let Action::Reply { card } = &run(G, "settings")[0] else { panic!() };
    let file = String::from_utf8(card.files[0].data.to_vec()).unwrap();
    assert!(file.contains("\"maxSaves\": 7"));
    let loaded = gb_core::backup::load_settings(&bot.settings, OTHER, &admin.id, &file, NOW + 3)
        .to_discord()
        .unwrap()
        .to_string();
    assert!(loaded.contains("Loaded **1** setting") && loaded.contains("Skipped 1 channel"), "{loaded}");
    assert_eq!(bot.settings.int(OTHER, "counting", "maxSaves"), 7);
    assert!(bot.settings.text(OTHER, "moderation", "logChannel").is_none());
    assert!(gb_core::backup::load_settings(&bot.settings, OTHER, &admin.id, "{}", NOW)
        .to_discord()
        .unwrap()
        .to_string()
        .contains("isn't a Good Boy settings file"));

    // undo walks back one change at a time, back to the default
    let undo = |who: &Member| {
        bot.on_button(
            &ButtonEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: who.clone(),
                id: "bkset:undo".into(),
                at_ms: NOW + 5,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    assert!(text(&undo(&Member { id: "1".into(), ..Default::default() })[0]).contains("permission"));
    assert!(text(&undo(&admin)[0]).contains("Undid **Mod log channel"));
    assert!(bot.settings.text(G, "moderation", "logChannel").is_none());
    undo(&admin);
    assert_eq!(bot.settings.int(G, "counting", "maxSaves"), 5);
    undo(&admin);
    assert!(!bot.settings.is_saved(G, "counting", "maxSaves"), "back to the default");
    assert!(text(&undo(&admin)[0]).contains("nothing to undo"));
}
