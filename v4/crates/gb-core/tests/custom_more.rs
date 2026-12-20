//! Custom commands: several random replies, link and role buttons, and a picture.

use gb_core::bot::RoleFacts;
use gb_core::perms::ADMINISTRATOR;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, Member, MessageEvent, Place};
use gb_data::Store;
use std::collections::HashMap;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;
const PINGS: &str = "950000000000000010";
const MODS: &str = "950000000000000011";
const STAFF: &str = "950000000000000012";

fn text(a: &Action) -> String {
    match a {
        Action::Reply { card } | Action::Send { card, .. } => card.to_discord().unwrap().to_string(),
        _ => panic!("not a card: {a:?}"),
    }
}
fn add(bot: &Bot, who: &Member, args: &[(&str, &str)]) -> String {
    let out = bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            name: "tags".into(),
            sub: Some("add".into()),
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: NOW,
            from_form: true,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    text(&out[0])
}
fn say(bot: &Bot, what: &str, pick: i64) -> Vec<Action> {
    let ev = MessageEvent {
        guild: G.into(),
        place: Place::channel(CH),
        author: Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() },
        id: "1".into(),
        text: what.into(),
        at_ms: NOW,
        ..Default::default()
    };
    bot.on_message(&ev, &mut |lo, hi| (lo + pick).min(hi))
        .into_iter()
        .filter(|a| matches!(a, Action::Send { .. }))
        .collect()
}

#[test]
fn random_replies_buttons_and_pictures() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let role = |name: &str, position: i64, perms: u64| RoleFacts {
        name: name.into(),
        position,
        perms,
        managed: false,
        mentionable: false,
        color: 0,
    };
    bot.directory.set_role_facts(
        G,
        HashMap::from([
            (PINGS.into(), role("Pings", 2, 0)),
            (MODS.into(), role("Mods", 3, ADMINISTRATOR)),
            (STAFF.into(), role("Staff", 9, 0)),
        ]),
        Some(10),
    );
    let admin = Member {
        id: "900000000000000009".into(),
        name: "Ada".into(),
        perms: ADMINISTRATOR,
        roles: vec![STAFF.into()],
        ..Default::default()
    };

    let made = add(&bot, &admin, &[("name", "fortune"), ("response", "Yes ||| No ||| Ask again later")]);
    assert!(made.contains("one of 3 replies at random"), "{made}");
    assert!(text(&say(&bot, "?fortune", 0)[0]).contains("Yes"));
    assert!(text(&say(&bot, "?fortune", 2)[0]).contains("Ask again later"));

    assert!(
        add(&bot, &admin, &[("name", "x"), ("response", "hi"), ("buttons", "Oops")]).contains("Label | link or role")
    );
    assert!(add(&bot, &admin, &[("name", "x"), ("response", "hi"), ("buttons", &format!("Mod me | <@&{MODS}>"))])
        .contains("powerful permissions"));
    assert!(add(&bot, &admin, &[("name", "x"), ("response", "hi"), ("image", "ftp://nope")]).contains("https://"));
    let ok = add(
        &bot,
        &admin,
        &[
            ("name", "links"),
            ("response", "Our stuff"),
            ("buttons", &format!("Website | https://example.com ; Get pinged | <@&{PINGS}>")),
            ("image", "https://example.com/a.png"),
        ],
    );
    assert!(ok.contains("Added"), "{ok}");
    let out = say(&bot, "?links", 0);
    let Action::Send { card, .. } = &out[0] else { panic!() };
    assert_eq!(card.buttons.len(), 2);
    assert!(card.buttons[0].id.starts_with("link:https://example.com") && card.buttons[1].id == "tagbtn:links:1");
    assert_eq!(card.images, vec!["https://example.com/a.png".to_string()]);

    let press = |m: &Member| {
        bot.on_button(
            &ButtonEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: m.clone(),
                id: "tagbtn:links:1".into(),
                at_ms: NOW,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    let kai = Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() };
    assert!(matches!(&press(&kai)[0], Action::Roles { add, .. } if add == &vec![PINGS.to_string()]));
    assert!(
        matches!(&press(&Member { roles: vec![PINGS.into()], ..kai.clone() })[0], Action::Roles { remove, .. } if remove == &vec![PINGS.to_string()])
    );
    // changing the command without buttons keeps them
    add(&bot, &admin, &[("name", "links"), ("response", "Our new stuff")]);
    let Action::Send { card, .. } = &say(&bot, "?links", 0)[0] else { panic!() };
    assert_eq!(card.buttons.len(), 2);
}
