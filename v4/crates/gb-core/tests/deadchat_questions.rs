//! Dead chat's conversation starters: over 10,000 built-in questions in many topics, asked in each server's own
//! order with no repeats until every one has been asked, mixed with the server's own, and an "Another question"
//! button under each ping.

use gb_core::deadchat::{questions, DeadChat};
use gb_core::{Action, Bot, ButtonEvent, Member, Place};
use gb_data::Store;
use serde_json::json;
use std::collections::HashSet;

const G: &str = "700000000000000001";
const G2: &str = "700000000000000002";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    for g in [G, G2] {
        bot.on_server(g, "Ghost Town");
        bot.db.get().set_module_enabled(g, "deadchat", true).unwrap();
    }
    (tmp, bot)
}
fn dc<'a>(bot: &'a Bot, guild: &'a str) -> DeadChat<'a> {
    DeadChat { db: &bot.db, settings: &bot.settings, dir: &bot.directory, guild }
}

#[test]
fn a_server_hears_every_question_once_before_any_comes_back() {
    let (_t, bot) = bot();
    let total = questions().len();
    let d = dc(&bot, G);
    let mut seen = HashSet::new();
    for n in 0..total {
        let q = d.next_question();
        assert!(seen.insert(q.clone()), "question {n} came back early: {q}");
    }
    assert_eq!(seen.len(), total);
    // then a new order begins
    let again: Vec<String> = (0..20).map(|_| d.next_question()).collect();
    assert!(again.iter().all(|q| seen.contains(q)));
    assert_eq!(again.iter().collect::<HashSet<_>>().len(), 20);
}

#[test]
fn servers_get_their_own_order_and_can_pick_topics() {
    let (_t, bot) = bot();
    let one: Vec<String> = (0..10).map(|_| dc(&bot, G).next_question()).collect();
    let two: Vec<String> = (0..10).map(|_| dc(&bot, G2).next_question()).collect();
    assert_ne!(one, two);
    // the first few are not all about the same thing
    assert!(one.iter().collect::<HashSet<_>>().len() == 10);
    bot.settings.set(G2, "deadchat", "topics", &json!(["furry", "cars"])).unwrap();
    let topic_of = |q: &str| questions().iter().find(|(_, x)| *x == q).map(|(t, _)| *t).unwrap();
    let picked: Vec<&str> = (0..200).map(|_| topic_of(&dc(&bot, G2).next_question())).collect();
    assert!(picked.iter().all(|t| *t == "furry" || *t == "cars"), "{picked:?}");
    assert!(picked.contains(&"furry") && picked.contains(&"cars"));
    // an unknown topic is ignored rather than leaving nothing to ask
    bot.settings.set(G2, "deadchat", "topics", &json!(["nonsense"])).unwrap();
    assert!(!dc(&bot, G2).next_question().is_empty());
}

#[test]
fn the_servers_own_starters_take_turns_without_coming_round_too_soon() {
    let (_t, bot) = bot();
    bot.settings.set(G, "deadchat", "starters", &json!(["Our own question one?", "Our own question two?"])).unwrap();
    let asked: Vec<String> = (0..80).map(|_| dc(&bot, G).next_question()).collect();
    assert_eq!(asked[0], "Our own question one?");
    assert!(questions().iter().any(|(_, x)| *x == asked[1]));
    assert_eq!(asked[2], "Our own question two?");
    for own in ["Our own question one?", "Our own question two?"] {
        let at: Vec<usize> = asked.iter().enumerate().filter(|(_, q)| *q == own).map(|(i, _)| i).collect();
        assert!(at.len() >= 2, "{own} {at:?}");
        assert!(at.windows(2).all(|w| w[1] - w[0] > 20), "{own} came back too soon: {at:?}");
    }
    let built_in: Vec<&String> = asked.iter().filter(|q| !q.starts_with("Our own")).collect();
    assert_eq!(built_in.iter().collect::<HashSet<_>>().len(), built_in.len(), "a built-in question came back");
}

#[test]
fn a_ping_has_another_question_button_that_waits_a_minute() {
    let (_t, bot) = bot();
    bot.settings.set(G, "deadchat", "channel", &json!(CH)).unwrap();
    let d = dc(&bot, G);
    d.check(NOW, &mut |lo, _| lo); // first look: notes the time
    let out = d.check(NOW + 2 * 3_600_000, &mut |lo, _| lo);
    let Some(Action::Send { card, .. }) = out.first() else { panic!("{out:?}") };
    assert!(card.lines[0].contains("quiet for 2 hours"), "{card:?}");
    assert!(card.buttons.iter().any(|b| b.id == "deadchat:another"));
    let press = |at: i64| {
        bot.on_button(
            &ButtonEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: Member { id: "900000000000000001".into(), ..Default::default() },
                id: "deadchat:another".into(),
                at_ms: at,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    let first = press(NOW + 2 * 3_600_000 + 1_000);
    assert!(
        matches!(&first[..], [Action::Send { card, .. }] if card.lines[0].contains("asked for another one")),
        "{first:?}"
    );
    let soon = press(NOW + 2 * 3_600_000 + 30_000);
    assert!(matches!(&soon[..], [Action::Reply { card }] if card.private), "{soon:?}");
    let later = press(NOW + 2 * 3_600_000 + 70_000);
    assert!(matches!(&later[..], [Action::Send { .. }]));
}
