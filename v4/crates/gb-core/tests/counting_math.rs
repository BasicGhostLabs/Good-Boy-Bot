//! Math mode in counting channels: it starts at random only when the channel is busy, lasts two minutes, gives
//! double XP (more for harder problems) and wrong answers never break the count.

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
fn reacted(out: &[Action]) -> Vec<String> {
    out.iter()
        .filter_map(|a| match a {
            Action::React { emoji, .. } => Some(emoji.clone()),
            _ => None,
        })
        .collect()
}
fn xp(bot: &Bot, who: &Member) -> i64 {
    bot.db
        .get()
        .data_get(G, "community", &format!("user:{}", who.id))
        .unwrap()
        .map_or(0, |v| v["xp"].as_i64().unwrap_or(0))
}
/// Count from `from` to `to`, three people taking turns a few seconds apart. Returns what the last number did.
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

#[test]
fn a_busy_channel_gets_a_math_round_and_wrong_answers_do_not_break_the_count() {
    let (_t, bot) = bot();
    let people = [m("900000000000000001"), m("900000000000000002"), m("900000000000000003")];
    let mut low = |lo: i64, _hi: i64| lo;
    // seven numbers in two minutes is not busy enough yet
    let out = count(&bot, &people, 1, 7, NOW, &mut low);
    assert!(!posted(&out).contains("Math mode"), "{}", posted(&out));
    // the eighth starts it (the roll here always says yes)
    let out = count(&bot, &people, 8, 8, NOW, &mut low);
    let text = posted(&out);
    assert!(text.contains("Math mode!") && text.contains("double XP") && text.contains("**12 + 12**"), "{text}");
    assert!(out.iter().any(|a| matches!(a, Action::Later { after_ms: 120_000, .. })), "it ends by itself");
    let t = NOW + 8 * 5_000;
    // counting pauses: the next number is just a wrong answer now, and nothing breaks
    let wrong = says(&bot, &people[0], "9", t + 1_000, &mut low);
    assert_eq!(reacted(&wrong), ["❌"]);
    assert!(posted(&wrong).is_empty(), "{}", posted(&wrong));
    // chatter is left alone
    assert!(says(&bot, &people[1], "ooh math", t + 2_000, &mut low).is_empty());
    let before = xp(&bot, &people[1]);
    let right = says(&bot, &people[1], "24", t + 3_000, &mut low);
    assert_eq!(reacted(&right), ["✅"]);
    assert!(posted(&right).contains("+20 XP"), "double the 10 XP a quick sum is worth: {}", posted(&right));
    assert!(xp(&bot, &people[1]) >= before + 20);
    // the next problem is asked straight away
    assert!(posted(&right).contains("**12 + 12**"));
    // once the two minutes are up, the round ends and counting carries on from 8
    let after = says(&bot, &people[2], "9", NOW + 8 * 5_000 + 120_001, &mut low);
    let text = posted(&after);
    assert!(text.contains("Math mode is over") && text.contains("next number is **9**"), "{text}");
    assert!(text.contains(&format!("<@{}> · 20 XP", people[1].id)), "{text}");
    assert_eq!(reacted(&after), ["✅"], "9 counted as normal");
}

#[test]
fn a_quiet_channel_never_gets_one_and_rounds_are_spaced_out() {
    let (_t, bot) = bot();
    let mut low = |lo: i64, _hi: i64| lo;
    // two people, however fast, are not "busy"
    let two = [m("900000000000000001"), m("900000000000000002")];
    let out = count(&bot, &two, 1, 30, NOW, &mut low);
    assert!(!posted(&out).contains("Math mode"));
    // a third joins: a round starts
    let three = [m("900000000000000001"), m("900000000000000002"), m("900000000000000003")];
    let mut started = None;
    for n in 31..=40 {
        let who = &three[(n as usize) % 3];
        let out = says(&bot, who, &n.to_string(), NOW + n * 5_000, &mut low);
        if posted(&out).contains("Math mode!") {
            started = Some(n);
            break;
        }
    }
    let n = started.expect("a round");
    let end = NOW + n * 5_000 + 120_000;
    assert!(!gb_core::countmath::end_if_over(&bot.db, G, CH, end - 1).iter().any(|a| matches!(a, Action::Send { .. })));
    assert!(posted(&gb_core::countmath::end_if_over(&bot.db, G, CH, end)).contains("Nobody solved"));
    // ended once only
    assert!(gb_core::countmath::end_if_over(&bot.db, G, CH, end + 5).is_empty());
    // busy again soon after: no new round for 30 minutes
    let out = count(&bot, &three, n + 1, n + 40, end, &mut low);
    assert!(!posted(&out).contains("Math mode!"));
    let later = end + 31 * 60_000;
    let mut again = false;
    for k in n + 41..n + 60 {
        let who = &three[(k as usize) % 3];
        if posted(&says(&bot, who, &k.to_string(), later + (k - n) * 5_000, &mut low)).contains("Math mode!") {
            again = true;
            break;
        }
    }
    assert!(again, "a new round can start after the wait");
}

#[test]
fn most_busy_moments_pass_without_a_round_and_it_can_be_turned_off() {
    let (_t, first) = bot();
    let bot = &first;
    let three = [m("900000000000000001"), m("900000000000000002"), m("900000000000000003")];
    // the roll says no (above the chance) every time
    let mut high = |_lo: i64, hi: i64| hi;
    let out = count(bot, &three, 1, 60, NOW, &mut high);
    assert!(!posted(&out).contains("Math mode"));
    let (_t2, bot2) = self::bot();
    bot2.settings.set(G, "counting", "mathMode", &serde_json::json!(false)).unwrap();
    let mut low = |lo: i64, _hi: i64| lo;
    let out = count(&bot2, &three, 1, 60, NOW, &mut low);
    assert!(!posted(&out).contains("Math mode"));
}

#[test]
fn without_levels_it_is_just_for_fun() {
    let (_t, bot) = bot();
    bot.db.get().set_module_enabled(G, "community", false).unwrap();
    let three = [m("900000000000000001"), m("900000000000000002"), m("900000000000000003")];
    let mut low = |lo: i64, _hi: i64| lo;
    let out = count(&bot, &three, 1, 8, NOW, &mut low);
    let text = posted(&out);
    assert!(text.contains("Math mode!") && !text.contains("XP"), "{text}");
    let right = says(&bot, &three[0], "24", NOW + 50_000, &mut low);
    assert!(posted(&right).contains("got it!") && !posted(&right).contains("XP"));
}
