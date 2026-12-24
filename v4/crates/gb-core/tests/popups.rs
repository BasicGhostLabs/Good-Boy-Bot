//! Which commands open a popup. Boxes that must be filled in are always asked in one. A few commands whose boxes are
//! all optional also open one when run bare, because bare they could only say "pick something".

use gb_core::{Action, Bot, CommandEvent, FieldKind, Member, Place};
use gb_data::Store;
use std::collections::BTreeMap;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    for m in gb_core::bot::MODULES {
        let _ = bot.db.get().set_module_enabled(G, m.id, true);
    }
    (tmp, bot)
}
fn run(bot: &Bot, name: &str, sub: Option<&str>, args: &[(&str, &str)]) -> Vec<Action> {
    let boss = Member { id: "900000000000000013".into(), name: "Boss".into(), perms: 8, ..Default::default() };
    let args: BTreeMap<String, String> = args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: boss,
            name: name.into(),
            sub: sub.map(str::to_string),
            args,
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}

#[test]
fn commands_that_could_only_say_pick_something_open_their_popup() {
    let (_t, bot) = bot();
    for (name, sub) in [
        ("ticket", Some("watch add")),
        ("verify", Some("reset")),
        ("profile", Some("edit")),
        ("tts", Some("voice")),
        ("starboard", Some("options")),
        ("xp", Some("boost remove")),
        ("report", None),
    ] {
        let out = run(&bot, name, sub, &[]);
        let Some(Action::Form { fields, title, .. }) = out.first() else {
            panic!("/{name} {}: {out:?}", sub.unwrap_or(""))
        };
        assert!(title.chars().count() <= 45 && !fields.is_empty() && fields.len() <= 5, "/{name}: {fields:?}");
        assert!(fields.iter().all(|f| f.label.chars().count() <= 45), "/{name}: {fields:?}");
    }
    // yes-or-no boxes are lists to pick from, not typed
    let out = run(&bot, "verify", Some("reset"), &[]);
    let Some(Action::Form { fields, .. }) = out.first() else { panic!() };
    assert!(fields.iter().all(|f| matches!(f.kind, FieldKind::Select(_))), "{fields:?}");
}

#[test]
fn quick_commands_still_run_straight_away() {
    let (_t, bot) = bot();
    // an emergency lock and a purge (which asks to confirm) don't wait on a popup; nor do the ones that show something
    for (name, sub) in [
        ("lockdown", Some("on")),
        ("purge", None),
        ("logs", Some("setup")),
        ("leaderboard", None),
        ("stats", Some("me")),
    ] {
        let out = run(&bot, name, sub, &[]);
        assert!(!matches!(out.first(), Some(Action::Form { .. })), "/{name}: {out:?}");
    }
    // a value typed in Discord's command bar runs a popup command as typed
    let out = run(&bot, "starboard", Some("options"), &[("self_star", "true")]);
    assert!(!matches!(out.first(), Some(Action::Form { .. })), "{out:?}");
}
