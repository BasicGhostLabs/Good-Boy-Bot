//! Members give and sell items to each other.

use gb_core::{Action, Bot, ButtonEvent, FormEvent, Member, Place};
use gb_data::Store;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;

#[test]
fn gift_and_sale() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let kai = Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() };
    let ada = Member { id: "900000000000000002".into(), name: "Ada".into(), ..Default::default() };
    {
        let db = bot.db.get();
        db.wallet(G, &kai.id, None, 0).unwrap();
        db.wallet(G, &ada.id, None, 0).unwrap();
        db.set_coins(G, &ada.id, 1000, "test").unwrap();
        for _ in 0..3 {
            db.item_add(G, &kai.id, "treat").unwrap();
        }
    }
    let form = |who: &Member, vals: &[(&str, &str)], at: i64| {
        bot.on_form(
            &FormEvent {
                guild: G.into(),
                place: Place::channel(CH),
                member: who.clone(),
                id: "mpx:trade:-".into(),
                values: vals.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
                at_ms: at,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    let qty =
        |who: &str| bot.db.get().items(G, who).unwrap().into_iter().find(|x| x.0 == "treat").map(|x| x.1).unwrap_or(0);
    let coins = |who: &str| bot.db.get().wallet(G, who, None, 0).unwrap().coins;

    // a gift goes over at once
    let out = form(&kai, &[("to", &ada.id), ("item", "treat"), ("qty", "1")], NOW);
    assert!(out.iter().any(|a| matches!(a, Action::Send { .. })), "{out:?}");
    assert_eq!((qty(&kai.id), qty(&ada.id)), (2, 1));
    // too many is refused
    let out = form(&kai, &[("to", &ada.id), ("item", "treat"), ("qty", "5")], NOW);
    assert!(format!("{out:?}").contains("only have 2"));

    // a sale waits for the buyer
    let out = form(&kai, &[("to", &ada.id), ("item", "treat"), ("qty", "2"), ("price", "300")], NOW + 1);
    let Some(Action::Send { card, .. }) = out.iter().find(|a| matches!(a, Action::Send { .. })) else {
        panic!("{out:?}")
    };
    let ok = card.buttons[0].id.clone();
    assert!(ok.starts_with("econ:trok:"));
    assert_eq!(qty(&kai.id), 2, "nothing moves before accepting");
    let press = |who: &Member, id: &str, at: i64| {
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
    };
    assert!(format!("{:?}", press(&kai, &ok, NOW + 2)).contains("Only the person"));
    let out = press(&ada, &ok, NOW + 2);
    assert!(format!("{out:?}").contains("bought"), "{out:?}");
    assert_eq!((qty(&kai.id), qty(&ada.id)), (0, 3));
    assert_eq!((coins(&kai.id), coins(&ada.id)), (300, 700));
    assert!(format!("{:?}", press(&ada, &ok, NOW + 3)).contains("over"), "an offer is used once");

    // the buyer can't pay: nothing moves
    bot.db.get().item_add(G, &kai.id, "treat").unwrap();
    let out = form(&kai, &[("to", &ada.id), ("item", "treat"), ("price", "5k")], NOW + 10);
    let Some(Action::Send { card, .. }) = out.iter().find(|a| matches!(a, Action::Send { .. })) else { panic!() };
    let id = card.buttons[0].id.clone();
    assert!(format!("{:?}", press(&ada, &id, NOW + 11)).contains("Not enough coins"));
    assert_eq!((qty(&kai.id), coins(&ada.id)), (1, 700));
    // and it runs out after a day
    assert!(format!("{:?}", press(&ada, &id, NOW + 10 + 86_400_001)).contains("ran out"));
}
