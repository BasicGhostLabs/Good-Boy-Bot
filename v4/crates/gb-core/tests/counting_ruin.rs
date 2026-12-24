//! People who keep breaking the count on purpose are warned, then timed out; honest mistakes are left alone.

use gb_core::{Action, Bot, CommandEvent, Member, MessageEvent, Place};
use gb_data::Store;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    for m in ["counting", "community"] {
        bot.db.get().set_module_enabled(G, m, true).unwrap();
    }
    let boss = m("900000000000000099");
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: Member { perms: gb_core::perms::ADMINISTRATOR, ..boss },
            name: "counting".into(),
            sub: Some("here".into()),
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
fn says(bot: &Bot, who: &Member, text: &str, at: i64, roll: &mut dyn FnMut(i64, i64) -> i64) -> Vec<Action> {
    bot.on_message(
        &MessageEvent {
            guild: G.into(),
            place: Place::channel(CH),
            author: who.clone(),
            id: format!("m{at}"),
            text: text.into(),
            at_ms: at,
            ..Default::default()
        },
        roll,
    )
}
fn posted(out: &[Action]) -> String {
    out.iter()
        .filter_map(|a| match a {
            Action::Send { card, .. } => {
                Some(format!("{} {}", card.title.clone().unwrap_or_default(), card.lines.join(" ")))
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" | ")
}
#[allow(dead_code)]
fn reacted(out: &[Action]) -> Vec<String> {
    out.iter()
        .filter_map(|a| match a {
            Action::React { emoji, .. } => Some(emoji.clone()),
            _ => None,
        })
        .collect()
}
#[allow(dead_code)]
fn xp(bot: &Bot, who: &Member) -> i64 {
    bot.db
        .get()
        .data_get(G, "community", &format!("user:{}", who.id))
        .unwrap()
        .map_or(0, |v| v["xp"].as_i64().unwrap_or(0))
}
/// Count from `from` to `to`, three people taking turns a few seconds apart. Returns what the last number did.
#[allow(dead_code)]
fn count(
    bot: &Bot,
    people: &[Member],
    from: i64,
    to: i64,
    start: i64,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Vec<Action> {
    let mut last = Vec::new();
    for n in from..=to {
        let who = &people[(n as usize) % people.len()];
        last = says(bot, who, &n.to_string(), start + n * 5_000, roll);
        assert!(!posted(&last).contains("broke the count"), "{n}: {}", posted(&last));
    }
    last
}

fn timeouts(out: &[Action]) -> Vec<i64> {
    out.iter()
        .filter_map(|a| match a {
            Action::Timeout { until_ms: Some(t), .. } => Some(*t),
            _ => None,
        })
        .collect()
}
/// Gets the count to 2, then `troll` sends a wrong number. Returns what the wrong number did.
fn break_once(bot: &Bot, troll: &Member, at: i64) -> Vec<Action> {
    let (a, b) = (m("900000000000000001"), m("900000000000000002"));
    let mut roll = |lo: i64, _hi: i64| lo;
    let n = bot
        .db
        .get()
        .data_get(G, "counting", &format!("count:{CH}"))
        .unwrap()
        .map_or(0, |v| v["n"].as_i64().unwrap_or(0));
    says(bot, &a, &(n + 1).to_string(), at, &mut roll);
    says(bot, &b, &(n + 2).to_string(), at + 1_000, &mut roll);
    says(bot, troll, "99", at + 2_000, &mut roll)
}

#[test]
fn a_member_who_keeps_breaking_the_count_is_warned_then_timed_out() {
    let (_tmp, bot) = bot();
    bot.settings.set(G, "counting", "mathMode", &serde_json::json!(false)).unwrap();
    let troll = m("900000000000000066");
    let first = break_once(&bot, &troll, NOW);
    assert!(posted(&first).contains("broke the count") && !posted(&first).contains("⚠️"), "{}", posted(&first));
    let second = break_once(&bot, &troll, NOW + 60_000);
    assert!(posted(&second).contains("One more and you'll be timed out for 10 minutes"), "{}", posted(&second));
    assert!(timeouts(&second).is_empty());
    let third = break_once(&bot, &troll, NOW + 120_000);
    let until = NOW + 120_000 + 2_000 + 10 * 60_000;
    assert_eq!(timeouts(&third), vec![until], "{third:?}");
    assert!(posted(&third).contains("timed out for 10 minutes"), "{}", posted(&third));
    // while it lasts their numbers are taken away and break nothing
    let mut roll = |lo: i64, _hi: i64| lo;
    says(&bot, &m("900000000000000001"), "1", NOW + 200_000, &mut roll);
    let held = says(&bot, &troll, "7", NOW + 201_000, &mut roll);
    assert!(matches!(held.as_slice(), [Action::Delete { .. }]), "{held:?}");
    assert!(says(&bot, &troll, "nice one", NOW + 202_000, &mut roll).is_empty());
    let next = says(&bot, &m("900000000000000002"), "2", NOW + 203_000, &mut roll);
    assert!(!posted(&next).contains("broke"), "the count carried on: {}", posted(&next));
    // doing it again the same day doubles the timeout
    let later = NOW + 30 * 60_000;
    break_once(&bot, &troll, later);
    break_once(&bot, &troll, later + 60_000);
    let again = break_once(&bot, &troll, later + 120_000);
    assert_eq!(timeouts(&again), vec![later + 122_000 + 20 * 60_000]);
}

#[test]
fn honest_mistakes_and_moderators() {
    let (_tmp, bot) = bot();
    bot.settings.set(G, "counting", "mathMode", &serde_json::json!(false)).unwrap();
    let mut roll = |lo: i64, _hi: i64| lo;
    let (a, b, c) = (m("900000000000000001"), m("900000000000000002"), m("900000000000000003"));
    // two people sending the same number at once: the slower one breaks nothing
    says(&bot, &a, "1", NOW, &mut roll);
    says(&bot, &b, "2", NOW + 1_000, &mut roll);
    let race = says(&bot, &c, "2", NOW + 2_000, &mut roll);
    assert!(!posted(&race).contains("broke"), "{}", posted(&race));
    assert!(!posted(&says(&bot, &c, "3", NOW + 3_000, &mut roll)).contains("broke"));
    // breaks spread over more than 10 minutes never add up
    let slow = m("900000000000000055");
    for k in 0..5 {
        let out = break_once(&bot, &slow, NOW + 100_000 + k * 11 * 60_000);
        assert!(timeouts(&out).is_empty() && !posted(&out).contains("⚠️"), "{k}: {}", posted(&out));
    }
    // a moderator gets the same; an admin can't be timed out by any bot, so they are only kept out of the game
    let moder = Member { perms: gb_core::perms::MODERATE_MEMBERS, ..m("900000000000000044") };
    let boss = Member { perms: gb_core::perms::ADMINISTRATOR, ..m("900000000000000045") };
    let t = NOW + 10 * 3_600_000;
    for k in 0..3 {
        break_once(&bot, &moder, t + k * 10_000);
        break_once(&bot, &boss, t + 40_000 + k * 10_000);
    }
    let mut roll = |lo: i64, _hi: i64| lo;
    assert!(matches!(says(&bot, &moder, "1", t + 100_000, &mut roll).as_slice(), [Action::Delete { .. }]));
    assert!(matches!(says(&bot, &boss, "1", t + 100_000, &mut roll).as_slice(), [Action::Delete { .. }]));
    // and a server can turn it off
    bot.settings.set(G, "counting", "ruinTimeout", &serde_json::json!(false)).unwrap();
    let free = m("900000000000000033");
    let t = NOW + 20 * 3_600_000;
    for k in 0..4 {
        let out = break_once(&bot, &free, t + k * 10_000);
        assert!(timeouts(&out).is_empty(), "{out:?}");
    }
}
