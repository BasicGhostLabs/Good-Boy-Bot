//! Tic-tac-toe, Connect Four and the daily word.

use gb_core::boardgames::{c4_move, c4_result, ttt_move, ttt_result};
use gb_core::dailyword::{score, word_for};
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, FormEvent, Member, Place};
use gb_data::Store;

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
fn b(s: &str) -> Vec<String> {
    s.chars().map(|c| if c == '.' { String::new() } else { c.to_string() }).collect()
}
fn m(id: &str) -> Member {
    Member { id: id.into(), name: format!("M{id}"), ..Default::default() }
}

#[test]
fn the_rules() {
    assert_eq!(ttt_result(&b("XXXOO....")).as_deref(), Some("X"));
    assert_eq!(ttt_result(&b("XOXXOOOXX")).as_deref(), Some("draw"));
    assert_eq!(ttt_result(&b("XO.......")), None);
    assert_eq!(ttt_move(&b("OO.XX...."), "O", "X"), Some(2), "wins first");
    assert_eq!(ttt_move(&b("XX..O...."), "O", "X"), Some(2), "then blocks");
    let mut c4 = vec![String::new(); 42];
    for col in 0..3 {
        c4[35 + col] = "X".into();
    }
    assert_eq!(c4_move(&c4, "O", "X"), Some(3), "blocks four in a row");
    c4[38] = "X".into();
    assert_eq!(c4_result(&c4).as_deref(), Some("X"));
    assert_eq!(score("crane", "crane"), "🟩🟩🟩🟩🟩");
    assert_eq!(score("eerie", "apple"), "⬛⬛⬛⬛🟩", "a repeated letter only counts as often as it's in the word");
    assert_eq!(score("lemon", "melon"), "🟨🟩🟨🟩🟩");
    assert_eq!(word_for(1).len(), 5);
    assert_ne!(word_for(1), word_for(2));
}

#[test]
fn playing_through_discord() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let run = |who: &Member, sub: &str, opp: Option<&Member>| {
        bot.on_command(
            &CommandEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: who.clone(),
                name: "fun".into(),
                sub: Some(sub.into()),
                target: opp.cloned(),
                at_ms: NOW,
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
    let (kai, rowan) = (m("900000000000000001"), m("900000000000000002"));

    // against Good Boy: it answers each move straight away
    let out = run(&kai, "tic-tac-toe", None);
    let Action::Reply { card } = &out[0] else { panic!() };
    assert_eq!(card.buttons.len(), 9);
    let corner = card.buttons[0].id.clone();
    let after = press(&kai, &corner);
    let Action::Update { card } = &after[0] else { panic!("{after:?}") };
    assert_eq!(card.buttons.iter().filter(|b| b.disabled).count(), 2, "my move and Good Boy's");
    assert!(text(&press(&rowan, &corner)[0]).contains("not in this game"));

    // two members take turns
    let out = run(&kai, "connect-four", Some(&rowan));
    let Action::Reply { card } = &out[0] else { panic!() };
    let col = |n: usize| card.buttons[n].id.clone();
    assert!(text(&press(&rowan, &col(0))[0]).contains("not your turn"));
    for _ in 0..3 {
        press(&kai, &col(0));
        press(&rowan, &col(1));
    }
    let won = press(&kai, &col(0));
    assert!(text(&won[0]).contains("<@900000000000000001> wins"), "{}", text(&won[0]));

    // the daily word
    let word = word_for(NOW / 86_400_000);
    let Action::Reply { card } = &run(&kai, "daily-word", None)[0] else { panic!() };
    assert!(matches!(&press(&kai, &card.buttons[0].id)[0], Action::Form { .. }));
    let guess = |w: &str| {
        bot.on_form(
            &FormEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: kai.clone(),
                id: "fun:dw".into(),
                values: [("word".to_string(), w.to_string())].into(),
                at_ms: NOW + 2,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    assert!(text(&guess("abc")[0]).contains("exactly 5 letters"));
    let done = guess(word);
    assert!(text(&done[0]).contains("Solved in **1/6**"), "{}", text(&done[0]));
    let shared = press(&kai, "fun:dw:share");
    assert!(
        text(&shared[0]).contains("**1/6**")
            && !text(&shared[0]).to_lowercase().contains(&format!("`{}", word.chars().next().unwrap()))
    );
}
