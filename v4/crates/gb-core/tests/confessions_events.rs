//! Confessions (anonymous posts, replies, staff approval, blocking) and the events calendar.

use gb_core::perms::ADMINISTRATOR;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, FormEvent, Member, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const CONF: &str = "800000000000000050";
const STAFF: &str = "800000000000000051";
const NOW: i64 = 1_800_000_000_000;

fn text(a: &Action) -> String {
    match a {
        Action::Reply { card }
        | Action::Update { card }
        | Action::Send { card, .. }
        | Action::Post { card, .. }
        | Action::Dm { card, .. }
        | Action::Edit { card, .. } => card.to_discord().unwrap().to_string(),
        _ => panic!("not a card: {a:?}"),
    }
}
fn setup() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.db.get().set_module_enabled(G, "confessions", true).unwrap();
    bot.db.get().set_module_enabled(G, "events", true).unwrap();
    (tmp, bot)
}
fn admin() -> Member {
    Member { id: "900000000000000009".into(), name: "Ada".into(), perms: ADMINISTRATOR, ..Default::default() }
}
fn kai() -> Member {
    Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() }
}

#[test]
fn confessions_stay_anonymous_and_staff_can_review() {
    let (_tmp, bot) = setup();
    let run = |who: &Member, args: &[(&str, &str)], at: i64| {
        bot.on_command(
            &CommandEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: who.clone(),
                name: "confess".into(),
                args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
                at_ms: at,
                from_form: true,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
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
    assert!(text(&run(&kai(), &[("text", "hi")], NOW)[0]).contains("aren't set up"));
    bot.settings.set(G, "confessions", "channel", &json!(CONF)).unwrap();
    let out = run(&kai(), &[("text", "I like pineapple pizza")], NOW);
    assert!(text(&out[0]).contains("Posted anonymously as #1"));
    let posted = text(&out[1]);
    assert!(posted.contains("Confession #1") && !posted.contains(&kai().id), "no trace of who sent it");
    assert!(text(&run(&kai(), &[("text", "again")], NOW + 1000)[0]).contains("You can post again"));
    // a reply from the button's form
    let reply = bot.on_form(
        &FormEvent {
            guild: G.into(),
            place: Place::channel(CONF),
            member: admin(),
            id: "conf:reply:1".into(),
            values: [("text".to_string(), "Same!".to_string())].into(),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(text(&reply[1]).contains("Anonymous reply to confession #1"));

    // staff approval first; the staff log knows who sent it
    bot.settings.set(G, "confessions", "staffChannel", &json!(STAFF)).unwrap();
    bot.settings.set(G, "confessions", "approveFirst", &json!(true)).unwrap();
    let out = run(&kai(), &[("text", "secret")], NOW + 600_000);
    assert!(text(&out[0]).contains("Staff check confessions"));
    assert!(matches!(&out[1], Action::Send { channel, .. } if channel == STAFF) && text(&out[1]).contains(&kai().id));
    assert_eq!(out.len(), 2, "not posted yet");
    assert!(text(&press(&kai(), "conf:ok:3")[0]).contains("Only staff"));
    let ok = press(&admin(), "conf:ok:3");
    assert!(text(&ok[0]).contains("Approved") && matches!(&ok[1], Action::Send { channel, .. } if channel == CONF));
    assert!(text(&press(&admin(), "conf:ok:3")[0]).contains("already handled"));
    assert!(text(&press(&admin(), "conf:block:3")[0]).contains("Blocked"));
    assert!(text(&run(&kai(), &[("text", "x")], NOW + 9_000_000)[0]).contains("can't post confessions"));
    assert!(text(&press(&admin(), "conf:block:3")[0]).contains("Unblocked"));
}

#[test]
fn events_take_answers_and_remind() {
    let (_tmp, bot) = setup();
    let run = |who: &Member, sub: &str| {
        bot.on_command(
            &CommandEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: who.clone(),
                name: "events".into(),
                sub: Some(sub.into()),
                at_ms: NOW,
                from_form: true,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    assert!(text(&run(&kai(), "create")[0]).contains("Only staff"));
    assert!(matches!(&run(&admin(), "create")[0], Action::Form { id, .. } if id == "evt:new"));
    let made = bot.on_form(
        &FormEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: admin(),
            id: "evt:new".into(),
            values: [("title", "Movie night"), ("when", "in 2 hours"), ("details", "Bring snacks"), ("channel", CH)]
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(text(&made[0]).contains("Posted **Movie night**"), "{made:?}");
    let Action::Post { note, .. } = &made[1] else { panic!() };
    bot.on_posted(G, note, "880000000000000777");
    let going = bot.on_button(
        &ButtonEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: kai(),
            id: "evt:going:1".into(),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(text(&going[0]).contains("Going (2)"), "{}", text(&going[0]));
    assert!(text(&run(&kai(), "mine")[0]).contains("Movie night"));
    assert!(text(&run(&kai(), "list")[0]).contains("Movie night"));
    let hour = 3_600_000;
    assert!(bot.on_tick(NOW + hour, &mut |lo, _| lo).iter().all(|(_, a)| !matches!(a, Action::Dm { .. })));
    let soon = bot.on_tick(NOW + 2 * hour - 10 * 60_000, &mut |lo, _| lo);
    assert_eq!(soon.iter().filter(|(_, a)| matches!(a, Action::Dm { .. })).count(), 2, "both people going");
    let start = bot.on_tick(NOW + 2 * hour + 1, &mut |lo, _| lo);
    assert!(start.iter().any(|(_, a)| matches!(a, Action::Send { ping, .. } if ping.contains(&kai().id))));
    assert!(start.iter().any(|(_, a)| matches!(a, Action::Edit { message, .. } if message == "880000000000000777")));
    assert!(
        bot.on_tick(NOW + 3 * hour, &mut |lo, _| lo).iter().all(|(_, a)| !matches!(a, Action::Send { .. })),
        "once"
    );
}
