//! Fishing extras: the aquarium, junk and Trash Bait (negative luck, heavier fish), and lasting luck.

use gb_core::fishing as F;
use gb_core::{Action, Bot, ButtonEvent, Member, Place};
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
    bot.settings.set(G, "games", "gamePictures", &json!(false)).unwrap();
    (tmp, bot)
}
fn kai() -> Member {
    Member { id: "900000000000000601".into(), name: "Kai".into(), ..Default::default() }
}
fn press(bot: &Bot, who: &Member, id: &str, values: &[String]) -> Vec<Action> {
    bot.on_button(
        &ButtonEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            id: id.into(),
            values: values.to_vec(),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn card(out: &[Action]) -> &gb_core::Card {
    match &out[0] {
        Action::Reply { card } | Action::Update { card } => card,
        other => panic!("{other:?}"),
    }
}
fn text(out: &[Action]) -> String {
    let c = card(out);
    format!("{} {}", c.title.clone().unwrap_or_default(), c.lines.join(" "))
}
fn add_fish(bot: &Bot, user: &str, n: usize) {
    let f = &F::fish_in("bay")[0];
    for k in 0..n {
        bot.db
            .get()
            .fish_bag_add(G, user, &f.id, f.rarity, None, false, 1.0 + k as f64, 10 + k as i64, "bay", NOW)
            .unwrap();
    }
}

#[test]
fn luck_shows_with_a_sign_and_tiny_amounts_keep_their_decimals() {
    assert_eq!(F::luck_text(0.05), "+5%");
    assert_eq!(F::luck_text(-0.25), "−25%");
    assert_eq!(F::luck_text(0.002), "+0.2%");
    assert_eq!(F::luck_text(0.0002), "+0.02%");
}

#[test]
fn trash_bait_costs_luck_but_fish_weigh_more() {
    let trash = F::bait_by_id("trash");
    assert!(trash.luck < 0.0 && trash.price == 0, "made from junk, never sold");
    // less luck means rarer fish are less likely
    let share = |luck: f64| {
        let w = F::rarity_weights(luck);
        w.last().unwrap().1 / w.iter().map(|x| x.1).sum::<f64>()
    };
    assert!(share(trash.luck) < share(0.0));
    // and luck never goes so low that a cast breaks
    let unlucky = F::roll_catch(
        &F::CastGear { biome: "bay", rod: "driftwood", bait: "trash", tackle: "none", stars: 1, bonus_luck: -5.0 },
        &mut || 0.99,
    );
    assert!(unlucky.weight > 0.0 && unlucky.value > 0);
    let cast = |bait: &str| {
        F::roll_catch(
            &F::CastGear { biome: "bay", rod: "driftwood", bait, tackle: "none", stars: 1, bonus_luck: 0.0 },
            &mut || 0.3,
        )
    };
    let (plain, heavy) = (cast("none"), cast("trash"));
    assert_eq!(plain.species, heavy.species);
    assert!(heavy.weight > plain.weight * 1.2 && heavy.value > plain.value, "{plain:?} {heavy:?}");
}

#[test]
fn lasting_luck_comes_from_whole_bestiaries_and_milestones() {
    assert!(F::lasting_luck(&[], 0).is_empty());
    let bay: Vec<String> = F::fish_in("bay").iter().map(|f| f.id.clone()).collect();
    let found: Vec<&str> = bay.iter().map(String::as_str).collect();
    let luck = F::lasting_luck(&found, 150);
    assert!(luck.iter().any(|(w, l)| w.contains("bestiary complete") && (*l - 0.002).abs() < 1e-12), "{luck:?}");
    assert!(luck.iter().any(|(w, l)| w == "100 fish caught" && (*l - 0.0002).abs() < 1e-12), "{luck:?}");
    // one fish short of the place: no bestiary bonus
    assert!(!F::lasting_luck(&found[1..], 0).iter().any(|(w, _)| w.contains("bestiary")));
}

#[test]
fn the_aquarium_keeps_fish_safe_from_the_sell_buttons() {
    let (_tmp, bot) = bot();
    let kai = kai();
    add_fish(&bot, &kai.id, 3);
    // the hub and the bag both lead to it
    assert!(card(&press(&bot, &kai, &format!("fh:{}:hub", kai.id), &[]))
        .buttons
        .iter()
        .any(|b| b.id == format!("fh:{}:tank", kai.id)));
    let tank = press(&bot, &kai, &format!("fh:{}:tank", kai.id), &[]);
    assert!(text(&tank).contains("Your aquarium") && text(&tank).contains("0 of 10 spots"), "{}", text(&tank));
    let sel = card(&tank).select.clone().expect("a menu to put fish in");
    assert_eq!(sel.id, format!("ftk:{}", kai.id));
    assert_eq!(sel.options.len(), 3);
    let best = sel.options[0].1.clone();
    let moved = press(&bot, &kai, &sel.id, std::slice::from_ref(&best));
    assert!(text(&moved).contains("Moved 1 fish into your aquarium"), "{}", text(&moved));
    // sell everything: the kept fish stays
    press(&bot, &kai, &format!("fh:{}:sellall", kai.id), &[]);
    assert_eq!(bot.db.get().fish_bag_totals(G, &kai.id).unwrap().0, 0);
    let kept = bot.db.get().fish_tank(G, &kai.id).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(format!("in:{}", kept[0].id), best);
    // a sell menu choice made before it moved can't sell it either
    let sold = press(&bot, &kai, &format!("fsel:{}", kai.id), &[kept[0].id.to_string()]);
    assert!(text(&sold).contains("already sold"), "{}", text(&sold));
    assert_eq!(bot.db.get().fish_tank(G, &kai.id).unwrap().len(), 1);
    // with the bag empty, the aquarium offers to take fish out
    let tank = press(&bot, &kai, &format!("fh:{}:tank", kai.id), &[]);
    let sel = card(&tank).select.clone().unwrap();
    assert!(sel.options[0].1.starts_with("out:"));
    let back = press(&bot, &kai, &sel.id, &[sel.options[0].1.clone()]);
    assert!(text(&back).contains("back to your bag"), "{}", text(&back));
    assert_eq!(bot.db.get().fish_bag_totals(G, &kai.id).unwrap().0, 1);
    // someone else can't use Kai's aquarium menu
    let other = Member { id: "900000000000000602".into(), name: "Rowan".into(), ..Default::default() };
    assert!(text(&press(&bot, &other, &sel.id, &["in:1".into()])).contains("belongs to someone else"));
}

#[test]
fn the_aquarium_has_room_for_ten_at_first() {
    let (_tmp, bot) = bot();
    let kai = kai();
    add_fish(&bot, &kai.id, 14);
    let ids: Vec<i64> = bot.db.get().fish_bag_top(G, &kai.id, 25).unwrap().iter().map(|f| f.id).collect();
    let moved = bot.db.get().fish_tank_put(G, &kai.id, &ids, 10).unwrap();
    assert_eq!(moved, 10);
    let tank = press(&bot, &kai, &format!("fh:{}:tank", kai.id), &[]);
    assert!(text(&tank).contains("10 of 10 spots"), "{}", text(&tank));
    // full: the menu only takes fish out
    assert!(card(&tank).select.as_ref().unwrap().options.iter().all(|o| o.1.starts_with("out:")));
    let left = bot.db.get().fish_bag_top(G, &kai.id, 25).unwrap();
    let full = press(&bot, &kai, &format!("ftk:{}", kai.id), &[format!("in:{}", left[0].id)]);
    assert!(text(&full).contains("aquarium is full"), "{}", text(&full));
}

#[test]
fn junk_becomes_trash_bait_in_the_shop() {
    let (_tmp, bot) = bot();
    let kai = kai();
    let set_junk = |n: i64| bot.db.get().data_set(G, "games", &format!("fishjunk:{}", kai.id), &json!(n)).unwrap();
    set_junk(1);
    let shop = press(&bot, &kai, &format!("fh:{}:shop", kai.id), &[]);
    assert!(text(&shop).contains("Trash Bait") && text(&shop).contains("You have 1 junk"), "{}", text(&shop));
    let make = card(&shop).buttons.iter().find(|b| b.id == format!("fh:{}:craft", kai.id)).unwrap();
    assert!(make.disabled, "one junk is not enough");
    assert!(text(&press(&bot, &kai, &format!("fh:{}:craft", kai.id), &[])).contains("You need 2 junk"));
    set_junk(5);
    let made = press(&bot, &kai, &format!("fh:{}:craft", kai.id), &[]);
    assert!(text(&made).contains("Made **10 Trash Bait** from 4 junk"), "{}", text(&made));
    assert_eq!(bot.db.get().fish_bait_stock(G, &kai.id).unwrap().get("trash"), Some(&10));
    assert!(text(&made).contains("You have 1 junk"), "{}", text(&made));
    // it shows up in the cast form once owned
    let pop = press(&bot, &kai, &format!("fh:{}:cast", kai.id), &[]);
    let Action::Form { fields, .. } = &pop[0] else { panic!("{pop:?}") };
    let bait = fields.iter().find(|f| f.id == "bait").unwrap();
    assert!(format!("{:?}", bait.kind).contains("trash"), "{:?}", bait.kind);
}
