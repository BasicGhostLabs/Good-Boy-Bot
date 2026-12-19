//! Party games (would you rather, truth or dare, never have I ever) and counting saves.

use gb_core::{Action, Bot, ButtonEvent, CommandEvent, Member, MessageEvent, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

fn text(a: &Action) -> String {
    match a {
        Action::Reply { card } | Action::Update { card } | Action::Send { card, .. } => {
            card.to_discord().unwrap().to_string()
        }
        _ => panic!("not a card: {a:?}"),
    }
}
fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    (tmp, bot)
}
fn m(id: &str) -> Member {
    Member { id: id.into(), name: format!("M{id}"), perms: gb_core::perms::ADMINISTRATOR, ..Default::default() }
}
fn run(bot: &Bot, who: &Member, name: &str, sub: &str, args: &[(&str, &str)]) -> Vec<Action> {
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            name: name.into(),
            sub: Some(sub.into()),
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: NOW,
            from_form: true,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn press(bot: &Bot, who: &Member, id: &str) -> Vec<Action> {
    bot.on_button(
        &ButtonEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            id: id.into(),
            at_ms: NOW + 5,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}

#[test]
fn would_you_rather_counts_one_vote_each() {
    let (_tmp, bot) = bot();
    let out = run(&bot, &m("900000000000000001"), "fun", "would-you-rather", &[]);
    let Action::Reply { card } = &out[0] else { panic!() };
    assert!(text(&out[0]).contains("be able to fly"));
    let (a, b) = (card.buttons[0].id.clone(), card.buttons[1].id.clone());
    press(&bot, &m("900000000000000001"), &a);
    let two = press(&bot, &m("900000000000000002"), &a);
    assert!(text(&two[0]).contains("2 votes") && text(&two[0]).contains("100%"));
    let moved = press(&bot, &m("900000000000000002"), &b);
    assert!(text(&moved[0]).contains("2 votes") && text(&moved[0]).contains("50%"));
    let back = press(&bot, &m("900000000000000002"), &b);
    assert!(text(&back[0]).contains("1 vote"), "pressing the same side again takes the vote back");
    assert!(matches!(&press(&bot, &m("900000000000000003"), "fun:wyrnew")[0], Action::Send { .. }));
}

#[test]
fn truth_or_dare_and_never_have_i_ever() {
    let (_tmp, bot) = bot();
    assert!(
        text(&run(&bot, &m("900000000000000001"), "fun", "truth-or-dare", &[("pick", "dare")])[0]).contains("🔥 Dare")
    );
    assert!(text(&press(&bot, &m("900000000000000002"), "fun:tod:truth")[0]).contains("🙊 Truth"));
    let out = run(&bot, &m("900000000000000001"), "fun", "never-have-i-ever", &[]);
    let Action::Reply { card } = &out[0] else { panic!() };
    let have = press(&bot, &m("900000000000000002"), &card.buttons[0].id.clone());
    assert!(text(&have[0]).contains("I have: **1**"));
}

#[test]
fn a_counting_save_keeps_the_count_going() {
    let (_tmp, bot) = bot();
    bot.db.get().set_module_enabled(G, "counting", true).unwrap();
    run(&bot, &m("900000000000000009"), "counting", "here", &[]);
    bot.settings.set(G, "counting", "saveEvery", &json!(2)).unwrap();
    let say = |who: &str, n: &str, k: i64| {
        bot.on_message(
            &MessageEvent {
                guild: G.into(),
                place: Place::channel(CH),
                author: Member { id: who.into(), name: "x".into(), ..Default::default() },
                id: format!("{k}"),
                text: n.into(),
                at_ms: NOW + k,
                ..Default::default()
            },
            &mut |lo, _| lo,
        )
    };
    say("900000000000000001", "1", 1);
    say("900000000000000002", "2", 2);
    let earned = say("900000000000000001", "1+2", 3);
    assert!(earned.iter().any(|a| matches!(a, Action::React { emoji, .. } if emoji == "🛟")), "{earned:?}");
    let saved = say("900000000000000001", "7", 4);
    assert!(saved.iter().any(|a| matches!(a, Action::Send { .. }) && text(a).contains("used a save")), "{saved:?}");
    assert!(
        say("900000000000000002", "4", 5).iter().any(|a| matches!(a, Action::React { emoji, .. } if emoji == "✅")),
        "the count carried on"
    );
    assert!(text(&run(&bot, &m("900000000000000001"), "counting", "saves", &[])[0]).contains("**0** saves"));
}
