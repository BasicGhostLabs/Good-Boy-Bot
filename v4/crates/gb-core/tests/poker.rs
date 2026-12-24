//! Multiplayer poker: a public table, private cards, coins moving from wallets to stacks and back, the raise popup,
//! the turn clock and idle tables closing.

use gb_core::casino::Games;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, FormEvent, Member, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    for m in ["games", "economy"] {
        bot.db.get().set_module_enabled(G, m, true).unwrap();
    }
    bot.settings.set(G, "economy", "startingCoins", &json!(5000)).unwrap();
    (tmp, bot)
}
fn m(n: u8) -> Member {
    Member { id: format!("9000000000000000{n:02}"), name: format!("P{n}"), ..Default::default() }
}
fn wallet(bot: &Bot, who: &Member) -> i64 {
    bot.db.get().wallet(G, &who.id, None, 5000).unwrap().coins
}
fn open(bot: &Bot, who: &Member, buyin: &str) -> Vec<Action> {
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            name: "poker".into(),
            args: [("buyin".to_string(), buyin.to_string())].into(),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn press(bot: &Bot, who: &Member, id: &str, at: i64) -> Vec<Action> {
    bot.on_button(
        &ButtonEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            id: id.into(),
            message: "555".into(),
            at_ms: at,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn card(out: &[Action]) -> &gb_core::Card {
    match &out[0] {
        Action::Reply { card } | Action::Update { card } | Action::Edit { card, .. } => card,
        other => panic!("{other:?}"),
    }
}
fn text(out: &[Action]) -> String {
    let c = card(out);
    format!("{} {}", c.title.clone().unwrap_or_default(), c.lines.join("\n"))
}
fn token(out: &[Action]) -> String {
    let b = card(out).buttons.iter().find(|b| b.id.starts_with("pk:join:")).expect("a join button");
    b.id["pk:join:".len()..].to_string()
}
/// Whose turn it is, from the table's footer.
fn turn_of<'a>(out: &[Action], players: &'a [Member]) -> &'a Member {
    let t = text(out);
    let line = t.lines().find(|l| l.contains("'s turn")).unwrap_or_else(|| panic!("{t}"));
    players.iter().find(|p| line.contains(&format!("{}'s turn", p.name))).unwrap()
}

#[test]
fn a_table_from_buy_in_to_cash_out_keeps_every_coin() {
    let (_tmp, bot) = bot();
    let (a, b, c) = (m(1), m(2), m(3));
    let players = [a.clone(), b.clone(), c.clone()];
    let opened = open(&bot, &a, "1000");
    // everyone in the channel sees the table
    assert!(matches!(&opened[0], Action::Reply { card } if !card.private), "{opened:?}");
    assert!(text(&opened).contains("Buy-in") && text(&opened).contains("Blinds 10/20"), "{}", text(&opened));
    let tk = token(&opened);
    assert_eq!(wallet(&bot, &a), 4000, "the buy-in moved to the table");
    // dealing alone is not possible
    assert!(text(&press(&bot, &a, &format!("pk:deal:{tk}"), NOW)).contains("At least 2 players"));
    // someone not seated can't deal
    assert!(text(&press(&bot, &b, &format!("pk:deal:{tk}"), NOW)).contains("Only players at the table"));
    press(&bot, &b, &format!("pk:join:{tk}"), NOW);
    let joined = press(&bot, &c, &format!("pk:join:{tk}"), NOW);
    assert!(text(&joined).contains("P3"), "{}", text(&joined));
    assert!(text(&press(&bot, &c, &format!("pk:join:{tk}"), NOW)).contains("already at this table"));
    let dealt = press(&bot, &b, &format!("pk:deal:{tk}"), NOW + 1);
    let t = text(&dealt);
    assert!(t.contains("Hand 1") && t.contains("**Pot**") && t.contains("'s turn"), "{t}");
    // the cards are private, and say the best hand so far
    let mine = press(&bot, &a, &format!("pk:cards:{tk}"), NOW + 2);
    assert!(card(&mine).private && text(&mine).contains("Your cards") && text(&mine).contains("Best hand now"));
    // only the player whose turn it is can act
    let first = turn_of(&dealt, &players).clone();
    let other = players.iter().find(|p| p.id != first.id).unwrap();
    assert!(text(&press(&bot, other, &format!("pk:call:{tk}"), NOW + 3)).contains("turn"));
    // the raise popup: too small is refused, then a real raise
    let pop = press(&bot, &first, &format!("pk:raise:{tk}"), NOW + 3);
    let Action::Form { id, fields, .. } = &pop[0] else { panic!("{pop:?}") };
    assert_eq!(fields[0].value.as_deref(), Some("40"));
    let raise = |to: &str| {
        bot.on_form(
            &FormEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: first.clone(),
                id: id.clone(),
                values: [("to".to_string(), to.to_string())].into(),
                at_ms: NOW + 4,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    assert!(text(&raise("25")).contains("smallest raise is to 40"));
    let raised = raise("100");
    assert!(text(&raised).contains("raised to 100"), "{}", text(&raised));
    // everyone calls or checks until the hand ends
    let mut out = raised;
    for k in 0..30 {
        if !text(&out).contains("'s turn") {
            break;
        }
        let who = turn_of(&out, &players).clone();
        out = press(&bot, &who, &format!("pk:call:{tk}"), NOW + 10 + k);
    }
    let t = text(&out);
    assert!(t.contains("wins") && t.contains("Next hand"), "{t}");
    // everyone cashes out: every coin is back in a wallet
    for p in &players {
        press(&bot, p, &format!("pk:leave:{tk}"), NOW + 100);
    }
    let total: i64 = players.iter().map(|p| wallet(&bot, p)).sum();
    assert_eq!(total, 15_000);
    assert!(text(&press(&bot, &a, &format!("pk:deal:{tk}"), NOW + 101)).contains("table has closed"));
}

#[test]
fn the_clock_acts_for_slow_players_and_quiet_tables_close() {
    let (_tmp, bot) = bot();
    let (a, b) = (m(1), m(2));
    let tk = token(&open(&bot, &a, "500"));
    press(&bot, &b, &format!("pk:join:{tk}"), NOW);
    press(&bot, &a, &format!("pk:deal:{tk}"), NOW + 1);
    let games = Games { db: &bot.db, settings: &bot.settings, guild: G };
    assert!(gb_core::poker::due(&games, NOW + 30_000).is_empty(), "still within the 60 seconds");
    let late = gb_core::poker::due(&games, NOW + 62_000);
    let Action::Edit { message, card, .. } = &late[0] else { panic!("{late:?}") };
    assert_eq!(message, "555");
    assert!(card.lines.join(" ").contains("took too long"), "{:?}", card.lines);
    // heads-up the dealer owed the big blind and folded, which ends the hand
    // half an hour later the table closes and pays everyone back
    let closed = gb_core::poker::due(&games, NOW + 62_000 + 31 * 60_000);
    assert!(text(&closed).contains("table closed"), "{}", text(&closed));
    assert_eq!(wallet(&bot, &a) + wallet(&bot, &b), 10_000);
    assert!(gb_core::poker::due(&games, NOW + 99 * 60_000).is_empty());
}

#[test]
fn a_buy_in_needs_the_coins_and_respects_the_limits() {
    let (_tmp, bot) = bot();
    let a = m(1);
    assert!(text(&open(&bot, &a, "9000")).contains("only have"), "{}", text(&open(&bot, &a, "9000")));
    assert!(text(&open(&bot, &a, "5")).contains("100"), "the smallest buy-in is 10 times the smallest bet");
    bot.settings.set(G, "games", "pokerEnabled", &json!(false)).unwrap();
    assert!(text(&open(&bot, &a, "1000")).contains("turned off"));
}
