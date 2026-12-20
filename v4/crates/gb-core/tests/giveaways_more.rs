//! Giveaway drops (first press wins), scheduled giveaways and bonus entries.

use gb_core::giveaways::draw_weighted;
use gb_core::perms::ADMINISTRATOR;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, Member, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;
const HOUR: i64 = 3_600_000;
const BONUS: &str = "950000000000000042";

fn text(a: &Action) -> String {
    match a {
        Action::Reply { card } | Action::Update { card } | Action::Send { card, .. } | Action::Post { card, .. } => {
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
fn run(bot: &Bot, who: &Member, sub: &str, args: &[(&str, &str)], at: i64) -> Vec<Action> {
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            name: "giveaway".into(),
            sub: Some(sub.into()),
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: at,
            from_form: true,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn press(bot: &Bot, who: &Member, id: &str, at: i64, pick: i64) -> Vec<Action> {
    bot.on_button(
        &ButtonEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            id: id.into(),
            at_ms: at,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, hi| (lo + pick).min(hi),
    )
}
fn admin() -> Member {
    Member { id: "900000000000000009".into(), name: "Ada".into(), perms: ADMINISTRATOR, ..Default::default() }
}
fn kai() -> Member {
    Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() }
}
fn rowan() -> Member {
    Member { id: "900000000000000002".into(), name: "Rowan".into(), ..Default::default() }
}

#[test]
fn weighted_draw_counts_entries_and_never_repeats() {
    let pool = vec![("a".to_string(), 1), ("b".to_string(), 3), ("a".to_string(), 1)];
    // tickets: a = 0, b = 1..3
    assert_eq!(draw_weighted(&pool, 1, &mut |_, _| 0), vec!["a"]);
    assert_eq!(draw_weighted(&pool, 1, &mut |_, _| 2), vec!["b"]);
    assert_eq!(draw_weighted(&pool, 5, &mut |lo, _| lo), vec!["a", "b"]);
}

#[test]
fn a_drop_goes_to_the_first_press_only() {
    let (_tmp, bot) = bot();
    assert!(text(&run(&bot, &kai(), "drop", &[("prize", "500 coins")], NOW)[0]).contains("Only admins can do that"));
    let out = run(&bot, &admin(), "drop", &[("prize", "500 coins")], NOW);
    assert!(text(&out[0]).contains("Drop posted"));
    let Action::Send { card, .. } = &out[1] else { panic!("{out:?}") };
    let id = card.buttons[0].id.clone();
    let first = press(&bot, &kai(), &id, NOW + 1, 0);
    assert!(matches!(&first[0], Action::Update { card } if card.buttons[0].disabled), "{first:?}");
    assert!(
        text(&first[1]).contains("grabbed **500 coins** first") && text(&first[1]).contains("500 coins were added")
    );
    assert_eq!(bot.db.get().coins(G, &kai().id).unwrap(), Some(500));
    assert!(text(&press(&bot, &rowan(), &id, NOW + 2, 0)[0]).contains("Too slow"));
    assert_eq!(bot.db.get().coins(G, &rowan().id).unwrap(), None);
}

#[test]
fn a_scheduled_giveaway_starts_by_itself_and_can_be_cancelled() {
    let (_tmp, bot) = bot();
    assert!(text(
        &run(&bot, &admin(), "schedule", &[("prize", "Nitro"), ("starts", "whenever"), ("duration", "1d")], NOW)[0]
    )
    .contains("couldn't tell when"));
    let made = run(
        &bot,
        &admin(),
        "schedule",
        &[("prize", "Nitro"), ("starts", "in 2 hours"), ("duration", "1d"), ("winners", "2")],
        NOW,
    );
    assert!(text(&made[0]).contains("Giveaway scheduled") && text(&made[0]).contains("1 day"), "{}", text(&made[0]));
    assert!(text(&run(&bot, &admin(), "list", &[], NOW)[0]).contains("🗓️ Nitro · Starts"));
    assert!(bot.on_tick(NOW + HOUR, &mut |lo, _| lo).is_empty(), "not yet");
    let started = bot.on_tick(NOW + 2 * HOUR + 1, &mut |lo, _| lo);
    assert!(matches!(&started[0].1, Action::Post { note, .. } if note == "gw:1"), "{started:?}");
    assert!(text(&started[0].1).contains("Nitro") && text(&started[0].1).contains("2 winners"));
    assert!(bot.on_tick(NOW + 3 * HOUR, &mut |lo, _| lo).is_empty(), "posted once");

    // canceling another one before it starts
    let made = run(&bot, &admin(), "schedule", &[("prize", "Cake"), ("starts", "in 1 hour"), ("duration", "1h")], NOW);
    let Action::Reply { card } = &made[0] else { panic!() };
    assert!(text(&press(&bot, &admin(), &card.buttons[0].id, NOW + 1, 0)[0]).contains("Canceled"));
    assert!(bot.on_tick(NOW + 2 * HOUR, &mut |lo, _| lo).iter().all(|(_, a)| !text(a).contains("Cake")));
}

#[test]
fn a_bonus_role_gives_more_entries() {
    let (_tmp, bot) = bot();
    bot.settings.set(G, "giveaways", "bonusRole", &json!(BONUS)).unwrap();
    bot.settings.set(G, "giveaways", "bonusEntries", &json!(3)).unwrap();
    run(&bot, &admin(), "start", &[("prize", "Nitro"), ("duration", "1h")], NOW);
    assert!(text(&press(&bot, &kai(), "gw:enter:1", NOW + 1, 0)[0]).contains("You're in!"));
    let booster = Member { roles: vec![BONUS.into()], ..rowan() };
    assert!(text(&press(&bot, &booster, "gw:enter:1", NOW + 2, 0)[0]).contains("**3 entries**"));
    // 4 tickets: Kai = 0, Rowan = 1..3; ticket 1 is Rowan's
    let ended = bot.on_tick(NOW + HOUR + 1, &mut |lo, hi| (lo + 1).min(hi));
    assert!(
        ended.iter().any(|(_, a)| matches!(a, Action::Send { ping, .. } if ping == &vec![rowan().id])),
        "{ended:?}"
    );
}
