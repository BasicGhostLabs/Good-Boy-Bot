//! Moderator stats, quarantine and mass bans.

use gb_core::perms::ADMINISTRATOR;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, Member, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;
const QROLE: &str = "950000000000000077";

fn text(a: &Action) -> String {
    let (Action::Reply { card } | Action::Update { card }) = a else { panic!("not a card: {a:?}") };
    card.to_discord().unwrap().to_string()
}
fn run(bot: &Bot, who: &Member, name: &str, target: Option<&Member>, args: &[(&str, &str)]) -> Vec<Action> {
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            name: name.into(),
            target: target.cloned(),
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: NOW,
            from_form: true,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}

#[test]
fn quarantine_takes_roles_and_gives_them_back() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let admin =
        Member { id: "900000000000000001".into(), name: "Ada".into(), perms: ADMINISTRATOR, ..Default::default() };
    let kai = Member {
        id: "123456789012345678".into(),
        name: "Kai".into(),
        roles: vec!["950000000000000001".into(), "950000000000000002".into()],
        ..Default::default()
    };
    assert!(text(&run(&bot, &admin, "quarantine", Some(&kai), &[])[0]).contains("Pick a quarantine role first"));
    bot.settings.set(G, "moderation", "quarantineRole", &json!(QROLE)).unwrap();
    let out = run(&bot, &admin, "quarantine", Some(&kai), &[("reason", "Compromised account")]);
    assert!(
        matches!(&out[0], Action::Roles { add, remove, .. } if add == &vec![QROLE.to_string()] && remove.len() == 2),
        "{out:?}"
    );
    let back = run(&bot, &admin, "quarantine", Some(&Member { roles: vec![QROLE.into()], ..kai.clone() }), &[]);
    assert!(
        matches!(&back[0], Action::Roles { add, remove, .. } if add.len() == 2 && remove == &vec![QROLE.to_string()]),
        "{back:?}"
    );
    // both are in the history and the stats
    let stats = text(&run(&bot, &admin, "modstats", None, &[])[0]);
    assert!(stats.contains("<@900000000000000001> · **2**") && stats.contains("1 quarantine"), "{stats}");
    // members can't
    assert!(text(&run(&bot, &kai, "quarantine", Some(&admin), &[])[0]).contains("permission"));
}

#[test]
fn mass_ban_asks_first_then_bans_every_id() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let admin =
        Member { id: "900000000000000001".into(), name: "Ada".into(), perms: ADMINISTRATOR, ..Default::default() };
    let ask =
        run(&bot, &admin, "massban", None, &[("ids", "123456789012345678, 223456789012345678 323456789012345678")]);
    assert!(text(&ask[0]).contains("Ban 3 users?"));
    let Action::Reply { card } = &ask[0] else { panic!() };
    let yes = card.buttons[0].id.clone();
    let press = |who: &Member, id: &str| {
        bot.on_button(
            &ButtonEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: who.clone(),
                id: id.into(),
                at_ms: NOW + 1,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    assert!(text(&press(&Member { id: "1".into(), ..Default::default() }, &yes)[0])
        .contains("expired or belongs to someone else"));
    let done = press(&admin, &yes);
    assert_eq!(done.iter().filter(|a| matches!(a, Action::Ban { .. })).count(), 3);
    assert!(text(&press(&admin, &yes)[0]).contains("expired"), "only once");
}
