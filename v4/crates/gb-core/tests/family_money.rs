//! The family wallet (economy and family working together) and harems: three or more people married together.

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
    for m in ["family", "economy"] {
        bot.db.get().set_module_enabled(G, m, true).unwrap();
    }
    bot.settings.set(G, "family", "maxPartners", &json!(5)).unwrap();
    bot.settings.set(G, "economy", "startingCoins", &json!(1000)).unwrap();
    (tmp, bot)
}
fn m(n: u8) -> Member {
    Member { id: format!("9000000000000000{n:02}"), name: format!("P{n}"), ..Default::default() }
}
fn cmd(bot: &Bot, who: &Member, name: &str, sub: Option<&str>, target: Option<&Member>) -> Vec<Action> {
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            name: name.into(),
            sub: sub.map(str::to_string),
            target: target.cloned(),
            at_ms: NOW,
            from_form: true,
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
            at_ms: at,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn form(bot: &Bot, who: &Member, id: &str, amount: &str) -> Vec<Action> {
    bot.on_form(
        &FormEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            id: id.into(),
            values: [("amount".to_string(), amount.to_string())].into(),
            at_ms: NOW + 10,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn text(out: &[Action]) -> String {
    out.iter()
        .filter_map(|a| match a {
            Action::Reply { card } | Action::Update { card } | Action::Send { card, .. } => {
                Some(format!("{} {}", card.title.clone().unwrap_or_default(), card.lines.join(" ")))
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" | ")
}
/// a proposes, b accepts: what the accepted card says
fn marry(bot: &Bot, a: &Member, b: &Member) -> String {
    let ask = cmd(bot, a, "marry", None, Some(b));
    let id = ask
        .iter()
        .find_map(|x| match x {
            Action::Reply { card } | Action::Send { card, .. } => {
                card.buttons.iter().find(|b| b.id.starts_with("fam:yes:")).map(|b| b.id.clone())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{ask:?}"));
    text(&press(bot, b, &id, NOW + 1))
}
fn coins(bot: &Bot, who: &Member) -> i64 {
    bot.db.get().wallet(G, &who.id, None, 1000).unwrap().coins
}
fn pot(bot: &Bot, who: &Member) -> Option<i64> {
    gb_core::famwallet::wallet(&bot.db, G, &who.id, NOW + 20).map(|w| w.coins)
}

#[test]
fn married_members_share_a_family_wallet() {
    let (_t, bot) = bot();
    let (a, b) = (m(1), m(2));
    coins(&bot, &a);
    coins(&bot, &b);
    assert!(pot(&bot, &a).is_none(), "single people have no family wallet");
    let said = marry(&bot, &a, &b);
    assert!(said.contains("Just married") && said.contains("family wallet"), "{said}");
    // the bank shows it, one press away
    let bank = cmd(&bot, &a, "bank", None, None);
    let Some(Action::Reply { card }) = bank.first() else { panic!() };
    assert!(card.lines.iter().any(|l| l.contains("Family wallet")), "{card:?}");
    let open = card.buttons.iter().find(|x| x.id.starts_with("econ:fam:")).expect("a Family wallet button").id.clone();
    assert!(text(&press(&bot, &a, &open, NOW + 2)).contains("Shared by"));
    assert!(text(&press(&bot, &b, &open, NOW + 2)).contains("belongs to someone else"));
    // put in and take out, from both sides
    let put = form(&bot, &a, "mpx:famin:-", "400");
    assert!(text(&put).contains("Put **400**"), "{}", text(&put));
    assert_eq!((coins(&bot, &a), pot(&bot, &b)), (600, Some(400)));
    let took = form(&bot, &b, "mpx:famout:-", "150");
    assert!(text(&took).contains("Took **150**"), "{}", text(&took));
    assert_eq!((coins(&bot, &b), pot(&bot, &a)), (1150, Some(250)));
    assert!(text(&form(&bot, &b, "mpx:famout:-", "999")).contains("only"), "can't take more than is there");
    assert!(text(&form(&bot, &a, "mpx:famin:-", "5000")).contains("only"), "can't put in more than you have");
    assert!(text(&form(&bot, &a, "mpx:famout:-", "all")).contains("Took **250**"));
    // /family info shows it too
    let info = text(&cmd(&bot, &a, "family", Some("info"), None));
    assert!(info.contains("Family wallet"), "{info}");
}

#[test]
fn three_or_more_married_together_are_a_harem_and_wallets_join() {
    let (_t, bot) = bot();
    let (a, b, c, d) = (m(1), m(2), m(3), m(4));
    for p in [&a, &b, &c, &d] {
        coins(&bot, p);
    }
    marry(&bot, &a, &b);
    marry(&bot, &c, &d);
    form(&bot, &a, "mpx:famin:-", "300");
    form(&bot, &c, "mpx:famin:-", "100");
    // b marries c: two couples become one harem of four, with one wallet holding both
    let said = marry(&bot, &b, &c);
    assert!(said.contains("harem of **4**"), "{said}");
    assert_eq!(pot(&bot, &d), Some(400));
    let card = text(&press(&bot, &a, &format!("econ:fam:{}", a.id), NOW + 30));
    assert!(card.contains("Harem wallet"), "{card}");
    let info = text(&cmd(&bot, &d, "family", Some("info"), None));
    assert!(info.contains("Harem of 4"), "{info}");
    // b divorces c: each side takes its share by head count
    let ask = cmd(&bot, &b, "family", Some("divorce"), Some(&c));
    let id = ask
        .iter()
        .find_map(|x| match x {
            Action::Reply { card } => card.buttons.iter().find(|x| x.id.starts_with("fam:div:")).map(|x| x.id.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{ask:?}"));
    press(&bot, &b, &id, NOW + 40);
    assert_eq!(pot(&bot, &a), Some(200));
    assert_eq!(pot(&bot, &d), Some(200));
    // a and b split up too: each gets their half back in their own wallet
    let before = (coins(&bot, &a), coins(&bot, &b));
    let ask = cmd(&bot, &a, "family", Some("divorce"), Some(&b));
    let id = ask
        .iter()
        .find_map(|x| match x {
            Action::Reply { card } => card.buttons.iter().find(|x| x.id.starts_with("fam:div:")).map(|x| x.id.clone()),
            _ => None,
        })
        .unwrap();
    press(&bot, &a, &id, NOW + 50);
    assert_eq!(pot(&bot, &a), None);
    assert_eq!((coins(&bot, &a), coins(&bot, &b)), (before.0 + 100, before.1 + 100));
}

#[test]
fn no_coins_are_made_or_lost_by_marriages_changing() {
    let (_t, bot) = bot();
    let people: Vec<Member> = (1..=6).map(m).collect();
    for p in &people {
        coins(&bot, p);
    }
    let total = |bot: &Bot| -> i64 {
        let mut pots = std::collections::BTreeMap::new();
        for p in &people {
            if let Some(w) = gb_core::famwallet::wallet(&bot.db, G, &p.id, NOW + 99) {
                pots.insert(w.id, w.coins);
            }
        }
        people.iter().map(|p| coins(bot, p)).sum::<i64>() + pots.values().sum::<i64>()
    };
    let start = total(&bot);
    marry(&bot, &people[0], &people[1]);
    marry(&bot, &people[1], &people[2]);
    form(&bot, &people[0], "mpx:famin:-", "777");
    form(&bot, &people[2], "mpx:famin:-", "333");
    marry(&bot, &people[3], &people[4]);
    form(&bot, &people[4], "mpx:famin:-", "101");
    marry(&bot, &people[2], &people[3]);
    form(&bot, &people[5], "mpx:famin:-", "50");
    assert_eq!(total(&bot), start);
    for (x, y) in [(1, 2), (2, 3), (0, 1)] {
        bot.db.get().family_divorce(G, &people[x].id, &people[y].id).unwrap();
        assert_eq!(total(&bot), start, "after {x} and {y} divorced");
    }
}
