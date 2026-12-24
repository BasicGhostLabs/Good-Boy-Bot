//! A server set to Polish gets Polish replies; English servers are untouched; "auto" follows each member's Discord.

use gb_core::{Action, Area, Bot, ButtonStyle, Card};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";

fn reply() -> Vec<Action> {
    vec![Action::Reply {
        card: Card::new(Area::General).title("Reputation").line("Spin the slot machine").button_with(
            "x",
            "Page",
            ButtonStyle::Plain,
            None,
        ),
    }]
}
fn words(a: &[Action]) -> String {
    let Action::Reply { card } = &a[0] else { panic!() };
    format!("{} | {} | {}", card.title.clone().unwrap_or_default(), card.lines.join(" "), card.buttons[0].label)
}

#[test]
fn the_server_language_decides() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let mut out = reply();
    gb_core::lang::localize(&bot.settings, G, Some("pl"), &mut out);
    assert_eq!(words(&out), "Reputation | Spin the slot machine | Page", "English by default");
    bot.settings.set(G, "core", "language", &json!("pl")).unwrap();
    let mut out = reply();
    gb_core::lang::localize(&bot.settings, G, None, &mut out);
    assert_eq!(words(&out), "Reputacja | Zakręć automatem | Strona");
    bot.settings.set(G, "core", "language", &json!("auto")).unwrap();
    let mut out = reply();
    gb_core::lang::localize(&bot.settings, G, Some("en-US"), &mut out);
    assert!(words(&out).starts_with("Reputation"));
    let mut out = reply();
    gb_core::lang::localize(&bot.settings, G, Some("pl"), &mut out);
    assert!(words(&out).starts_with("Reputacja"));
}

#[test]
fn every_language_can_be_picked_and_auto_finds_it() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let cases = [
        ("es", "es-419", "Reputación | Gira la tragaperras | Página"),
        ("pt-BR", "pt-BR", "Reputação | Gire o caça-níqueis | Página"),
        ("fr", "fr", "Réputation | Lancer la machine à sous | Page"),
        ("de", "de", "Ruf | Dreh am Spielautomaten | Seite"),
    ];
    for (code, _, want) in cases {
        bot.settings.set(G, "core", "language", &json!(code)).unwrap();
        let mut out = reply();
        gb_core::lang::localize(&bot.settings, G, None, &mut out);
        assert_eq!(words(&out), want, "{code} picked for the server");
    }
    bot.settings.set(G, "core", "language", &json!("auto")).unwrap();
    for (_, locale, want) in cases {
        let mut out = reply();
        gb_core::lang::localize(&bot.settings, G, Some(locale), &mut out);
        assert_eq!(words(&out), want, "{locale} member with auto");
    }
    // Spanish from Spain uses the same list as Latin American Spanish
    let mut out = reply();
    gb_core::lang::localize(&bot.settings, G, Some("es-ES"), &mut out);
    assert!(words(&out).starts_with("Reputación"));
}
