//! Counting carries on from what members posted while Good Boy was off.

use gb_core::{Action, Bot, CommandEvent, Member, MessageEvent, Place};
use gb_data::Store;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

fn bot() -> (tempfile::TempDir, Bot) {
    with("here")
}
fn with(sub: &str) -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    for m in ["counting", "community"] {
        bot.db.get().set_module_enabled(G, m, true).unwrap();
    }
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: Member { perms: gb_core::perms::ADMINISTRATOR, ..m("900000000000000099") },
            name: "counting".into(),
            sub: Some(sub.into()),
            at_ms: NOW,
            from_form: true,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    (tmp, bot)
}
fn m(id: &str) -> Member {
    Member { id: id.into(), name: format!("M{}", &id[id.len() - 2..]), ..Default::default() }
}
fn msg(who: &Member, id: u64, text: &str) -> MessageEvent {
    MessageEvent {
        guild: G.into(),
        place: Place::channel(CH),
        author: who.clone(),
        id: id.to_string(),
        text: text.into(),
        at_ms: NOW + id as i64,
        ..Default::default()
    }
}
fn all_text(actions: &[Action]) -> String {
    format!("{actions:?}")
}

#[test]
fn counting_picks_up_from_the_numbers_posted_while_the_bot_was_off_and_dms_wrong_ones() {
    let (_t, bot) = bot();
    let (a, b) = (m("100000000000000001"), m("100000000000000002"));
    // counted live up to 2
    bot.on_message(&msg(&a, 10, "1"), &mut |lo, _| lo);
    bot.on_message(&msg(&b, 11, "2"), &mut |lo, _| lo);
    assert_eq!(bot.counting_catch_up_from(G), vec![(CH.to_string(), "11".to_string())]);
    // then the bot was off; newest first, the way Discord may send them
    let missed = vec![
        msg(&a, 17, "5"),
        msg(&b, 16, "hello"),
        msg(&a, 15, "7"),
        msg(&b, 14, "4"),
        msg(&a, 13, "3"),
        msg(&b, 12, "2"),
        msg(&b, 11, "2"), // already counted live: skipped
    ];
    let out = bot.counting_catch_up(G, CH, &missed, &mut |lo, _| lo);
    let said = all_text(&out);
    assert!(said.contains("up to **5**") && said.contains("next number is **6**"), "{said}");
    // one DM each to the two who got one wrong
    let dms: Vec<String> = out.iter().filter(|x| matches!(x, Action::Dm { .. })).map(|d| format!("{d:?}")).collect();
    assert_eq!(dms.len(), 2, "{said}");
    assert!(dms.iter().any(|d| d.contains(&a.id) && d.contains("\\\"7\\\"")), "{dms:?}");
    assert!(dms.iter().any(|d| d.contains(&b.id) && d.contains("\\\"2\\\"")), "{dms:?}");
    // nothing was reset: counting goes on at 6, and no "broke the count"
    assert!(!said.contains("broke"));
    let next = bot.on_message(&msg(&b, 18, "6"), &mut |lo, _| lo);
    assert!(!all_text(&next).contains("broke"), "{next:?}");
    // a second catch-up with the same messages changes nothing
    let again = bot.counting_catch_up(G, CH, &missed, &mut |lo, _| lo);
    assert!(again.is_empty(), "{again:?}");
}

#[test]
fn nothing_is_said_when_nobody_counted_while_the_bot_was_off() {
    let (_t, bot) = bot();
    let a = m("100000000000000001");
    bot.on_message(&msg(&a, 10, "1"), &mut |lo, _| lo);
    let out = bot.counting_catch_up(G, CH, &[msg(&a, 11, "just chatting")], &mut |lo, _| lo);
    assert!(out.is_empty(), "{out:?}");
    // a game that never started has nowhere to carry on from
    let (_t2, fresh) = self::bot();
    assert!(fresh.counting_catch_up_from(G).is_empty());
}

#[test]
fn counting_twice_in_a_row_while_the_bot_was_off_is_skipped_when_one_at_a_time_is_on() {
    let (_t, bot) = bot();
    bot.settings.set(G, "counting", "oneAtATime", &serde_json::json!(true)).unwrap();
    let (a, b) = (m("100000000000000001"), m("100000000000000002"));
    bot.on_message(&msg(&a, 10, "1"), &mut |lo, _| lo);
    let out = bot.counting_catch_up(G, CH, &[msg(&b, 11, "2"), msg(&b, 12, "3"), msg(&a, 13, "3")], &mut |lo, _| lo);
    let said = all_text(&out);
    assert!(said.contains("up to **3**"), "{said}");
    assert_eq!(out.iter().filter(|x| matches!(x, Action::Dm { .. })).count(), 1);
}

#[test]
fn the_word_chain_carries_on_too() {
    let (_t, bot) = with("words-here");
    let (a, b) = (m("100000000000000001"), m("100000000000000002"));
    bot.on_message(&msg(&a, 10, "apple"), &mut |lo, _| lo);
    assert_eq!(bot.counting_catch_up_from(G), vec![(CH.to_string(), "10".to_string())]);
    let out = bot.counting_catch_up(
        G,
        CH,
        &[msg(&b, 11, "eagle"), msg(&a, 12, "zebra"), msg(&a, 13, "egg")],
        &mut |lo, _| lo,
    );
    let said = all_text(&out);
    assert!(said.contains("the last word was **egg**"), "{said}");
    assert_eq!(out.iter().filter(|x| matches!(x, Action::Dm { .. })).count(), 1, "{said}");
    // the next word must start with g
    let next = bot.on_message(&msg(&b, 14, "goat"), &mut |lo, _| lo);
    assert!(!all_text(&next).contains("broke"), "{next:?}");
}
