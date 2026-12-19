//! Daily quests: counted from real activity, paid once, with a bonus for all three.

use gb_core::quests::todays;
use gb_core::{Action, Bot, CommandEvent, Member, MessageEvent, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

fn text(a: &Action) -> String {
    let (Action::Reply { card } | Action::Update { card }) = a else { panic!("not a card: {a:?}") };
    card.to_discord().unwrap().to_string()
}

#[test]
fn chat_quests_count_spaced_messages_and_pay_once() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    // a member whose quests today include a chat one
    let id = (0..500)
        .map(|n| format!("1234567890123{n:05}"))
        .find(|id| todays(id, NOW).iter().any(|q| q.0 == "chat"))
        .unwrap();
    let kai = Member { id: id.clone(), name: "Kai".into(), ..Default::default() };
    let card = text(
        &bot.on_command(
            &CommandEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: kai.clone(),
                name: "quests".into(),
                at_ms: NOW,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )[0],
    );
    assert!(
        card.contains("Today's quests") && card.contains("Send 20 messages") && card.contains("**0/20**"),
        "{card}"
    );
    let coins = |bot: &Bot| bot.db.get().wallet(G, &id, None, 500).map(|w| w.coins).unwrap_or(0);
    let says = |at: i64| MessageEvent {
        guild: G.into(),
        place: Place::channel(CH),
        author: kai.clone(),
        id: format!("{at}"),
        text: "hi".into(),
        mentions: 0,
        mentioned: Vec::new(),
        files: Vec::new(),
        at_ms: at,
    };
    // spam inside 15 seconds counts once
    for k in 0..10 {
        bot.on_message(&says(NOW + k * 1000), &mut |lo, _| lo);
    }
    let before = coins(&bot);
    let mut finished = Vec::new();
    for k in 1..=19 {
        finished.push(bot.on_message(&says(NOW + k * 20_000), &mut |lo, _| lo));
    }
    assert!(finished[..18]
        .iter()
        .all(|a| !a.iter().any(|x| matches!(x, Action::React { emoji, .. } if emoji == "📜"))));
    assert!(
        finished[18].iter().any(|x| matches!(x, Action::React { emoji, .. } if emoji == "📜")),
        "the 20th spaced message finishes it"
    );
    assert_eq!(coins(&bot) - before, 100);
    bot.on_message(&says(NOW + 30 * 20_000), &mut |lo, _| lo);
    assert_eq!(coins(&bot) - before, 100, "paid once");
    // switched off: no quests
    bot.settings.set(G, "economy", "questReward", &json!(0)).unwrap();
    let off = text(
        &bot.on_command(
            &CommandEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: kai.clone(),
                name: "quests".into(),
                at_ms: NOW,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )[0],
    );
    assert!(off.contains("switched off"));
}

#[test]
fn a_server_goal_fills_up_and_rewards_everyone_who_helped() {
    use gb_core::FormEvent;
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.settings.set(G, "economy", "goalName", &json!("Movie night")).unwrap();
    bot.settings.set(G, "economy", "goalCoins", &json!(800)).unwrap();
    bot.settings.set(G, "economy", "goalRole", &json!("950000000000000001")).unwrap();
    let kai = Member { id: "123456789012345678".into(), name: "Kai".into(), ..Default::default() };
    let rowan = Member { id: "223456789012345678".into(), name: "Rowan".into(), ..Default::default() };
    let chip = |who: &Member, amount: &str| {
        bot.on_form(
            &FormEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: who.clone(),
                id: "mpx:goal:-".into(),
                values: [("amount".to_string(), amount.to_string())].into_iter().collect(),
                at_ms: NOW,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    let first = chip(&kai, "500");
    assert!(text(&first[0]).contains("toward **Movie night**") && text(&first[0]).contains("300"), "{first:?}");
    assert!(text(&chip(&rowan, "9999")[0]).contains("only have"));
    let done = chip(&rowan, "all");
    assert_eq!(done.iter().filter(|a| matches!(a, Action::Roles { .. })).count(), 2);
    assert!(done.iter().any(|a| matches!(a, Action::Reply { card } if card.to_discord().unwrap().to_string().contains("Goal reached: Movie night"))));
    assert_eq!(
        bot.db.get().wallet(G, &rowan.id, None, 500).unwrap().coins,
        200,
        "only what the goal still needed was taken"
    );
}
