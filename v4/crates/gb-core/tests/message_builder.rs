//! The message builder: form, preview with Post / Edit, then posted.

use gb_core::perms::ADMINISTRATOR;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, FormEvent, Member, Place};
use gb_data::Store;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

#[test]
fn build_preview_and_post() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.db.get().set_module_enabled(G, "messages", true).unwrap();
    let admin =
        Member { id: "900000000000000001".into(), name: "Ada".into(), perms: ADMINISTRATOR, ..Default::default() };
    let out = bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: admin.clone(),
            name: "say".into(),
            sub: Some("build".into()),
            at_ms: NOW,
            from_form: true,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(matches!(&out[0], Action::Form { id, fields, .. } if id == "say:build" && fields.len() == 5), "{out:?}");
    let send = |vals: &[(&str, &str)]| {
        bot.on_form(
            &FormEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: admin.clone(),
                id: "say:build".into(),
                values: vals.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
                at_ms: NOW,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    let bad = send(&[("text", "Hi"), ("buttons", "Site | ftp://x"), ("channel", "800000000000000002")]);
    let Action::Reply { card } = &bad[0] else { panic!() };
    assert!(card.lines[0].contains("needs an https:// link") && card.buttons[0].id == "say:edit");
    let good = send(&[
        ("title", "Rules"),
        ("text", "Be kind"),
        ("look", "#5865F2 https://example.com/a.png"),
        ("buttons", "Site | https://example.com"),
        ("channel", "800000000000000002"),
    ]);
    let Action::Reply { card } = &good[0] else { panic!() };
    assert!(
        card.private && card.images == vec!["https://example.com/a.png".to_string()] && card.accent == Some(0x5865F2)
    );
    assert_eq!(
        card.buttons.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(),
        ["Site", "Post it", "Edit", "Add a picture"]
    );
    let press = |id: &str| {
        bot.on_button(
            &ButtonEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: admin.clone(),
                id: id.into(),
                at_ms: NOW,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    assert!(
        matches!(&press("say:edit")[0], Action::Form { fields, .. } if fields[1].value.as_deref() == Some("Be kind")),
        "Edit opens the form filled in"
    );
    let posted = press("say:post");
    assert!(
        matches!(&posted[1], Action::Send { channel, card, .. } if channel == "800000000000000002" && !card.private && card.buttons.len() == 1),
        "{posted:?}"
    );
}
