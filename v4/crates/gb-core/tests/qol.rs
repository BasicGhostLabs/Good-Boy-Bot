//! Small helps: "Turn on" when a feature is off, and the check-up button.

use gb_core::perms::ADMINISTRATOR;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, Member, Place};
use gb_data::Store;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

#[test]
fn turn_on_from_the_answer() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let admin =
        Member { id: "900000000000000009".into(), name: "Ada".into(), perms: ADMINISTRATOR, ..Default::default() };
    let kai = Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() };
    let run = |who: &Member| {
        bot.on_command(
            &CommandEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: who.clone(),
                name: "events".into(),
                sub: Some("list".into()),
                at_ms: NOW,
                from_form: true,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    let Action::Reply { card } = &run(&kai)[0] else { panic!() };
    assert!(card.buttons.is_empty(), "members don't get the button");
    let Action::Reply { card } = &run(&admin)[0] else { panic!() };
    assert_eq!(card.buttons[0].id, "modon:events");
    let press = |who: &Member, id: &str| {
        bot.on_button(
            &ButtonEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: who.clone(),
                id: id.into(),
                at_ms: NOW,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    assert!(matches!(&press(&kai, "modon:events")[0], Action::Reply { .. }));
    assert!(!bot.db.get().module_enabled(G, "events").unwrap());
    press(&admin, "modon:events");
    assert!(bot.db.get().module_enabled(G, "events").unwrap());
    assert!(matches!(&run(&kai)[0], Action::Reply { card } if card.title.as_deref() == Some("📅 Coming up")));
    assert!(!press(&admin, "health:run").is_empty());
}

#[test]
fn closed_dms_are_told_once() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let kai = Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() };
    let run = || {
        bot.on_command(
            &CommandEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: kai.clone(),
                name: "ping".into(),
                at_ms: NOW,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    let told = |out: &[Action]| out.iter().any(|a| format!("{a:?}").contains("DMs are closed"));
    assert!(!told(&run()));
    bot.on_dm_failed(G, &kai.id);
    assert!(told(&run()), "the next answer says it");
    assert!(!told(&run()), "only once");
    bot.on_dm_failed(G, &kai.id);
    bot.on_dm_sent(G, &kai.id);
    assert!(!told(&run()), "a DM that went through clears it");
}

#[test]
fn save_a_message() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let kai = Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() };
    let args = [
        ("channel_id", CH),
        ("message_id", "810000000000000001"),
        ("author_id", "900000000000000002"),
        ("text", "Raid night is Friday at 8"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    let out = bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: kai.clone(),
            name: "Save message".into(),
            args,
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    let Action::Reply { card } = &out[0] else { panic!("{out:?}") };
    assert_eq!(card.buttons[2].id, "remsave:1440");
    let Some(Action::Dm { card: dm, .. }) = out.iter().find(|a| matches!(a, Action::Dm { .. })) else { panic!() };
    assert!(format!("{dm:?}").contains("Raid night") && dm.buttons[0].id.contains("/810000000000000001"));
    let out = bot.on_button(
        &ButtonEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: kai.clone(),
            id: "remsave:1440".into(),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(format!("{out:?}").contains("remind you"), "{out:?}");
    let list = bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: kai.clone(),
            name: "remind".into(),
            sub: Some("list".into()),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(format!("{list:?}").contains("About this message"), "{list:?}");
}
