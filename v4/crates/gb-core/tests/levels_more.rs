//! Levels: importing from other bots, seasons, prestige and leaderboard pages.

use gb_core::perms::ADMINISTRATOR;
use gb_core::{levelimport, Action, Bot, ButtonEvent, CommandEvent, FormEvent, Member, Place};
use gb_data::{level_of, xp_for_level, Store};
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const NOW: i64 = 1_800_000_000_000;
const KAI: &str = "123456789012345678";
const ROWAN: &str = "223456789012345678";

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    (tmp, bot)
}
fn member(id: &str, name: &str, perms: u64) -> Member {
    Member { id: id.into(), name: name.into(), perms, ..Default::default() }
}
fn text(a: &Action) -> String {
    let (Action::Reply { card } | Action::Update { card } | Action::Send { card, .. }) = a else {
        panic!("not a card: {a:?}")
    };
    card.to_discord().unwrap().to_string().replace("\\n", "\n")
}
fn run(bot: &Bot, who: &Member, name: &str, sub: Option<&str>, target: Option<&Member>) -> Vec<Action> {
    let ev = CommandEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: who.clone(),
        name: name.into(),
        sub: sub.map(str::to_string),
        target: target.cloned(),
        at_ms: NOW,
        from_form: true,
        ..Default::default()
    };
    bot.on_command(&ev, &|_| None, &mut |lo, _| lo)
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
fn xp(bot: &Bot, who: &str) -> i64 {
    bot.db.get().xp(G, who).unwrap()
}
fn set_xp(bot: &Bot, who: &str, xp: i64) {
    bot.db
        .get()
        .data_set(G, "community", &format!("user:{who}"), &json!({ "xp": xp, "messages": 0, "rep": 0 }))
        .unwrap();
}

#[test]
fn import_opens_a_form_and_keeps_the_higher_xp() {
    let (_t, bot) = bot();
    let admin = member("900000000000000001", "Admin", ADMINISTRATOR);
    let out = run(&bot, &admin, "xp", Some("import"), None);
    assert!(matches!(&out[0], Action::Form { id, .. } if id == "lvimport"));
    // members can't
    let pup = member(KAI, "Kai", 0);
    assert!(text(&run(&bot, &pup, "xp", Some("import"), None)[0]).contains("permission"));
    // the form asks for MEE6 (read for you) or a file from Discord
    let form = |values: &[(&str, &str)], file: Option<(&str, &str)>| FormEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: admin.clone(),
        id: "lvimport".into(),
        values: values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        files: file
            .map(|(n, u)| [("file".to_string(), vec![(n.to_string(), u.to_string(), 100)])].into_iter().collect())
            .unwrap_or_default(),
        at_ms: NOW,
        ..Default::default()
    };
    let mee6 = bot.on_form(&form(&[("source", "mee6"), ("mode", "higher")], None), &|_| None, &mut |lo, _| lo);
    assert!(
        matches!(&mee6[0], Action::Fetch(f) if matches!(**f, gb_core::integrations::Fetch::LevelsImport { file: None, replace: false }))
    );
    let bad = bot.on_form(
        &form(&[("source", "file"), ("mode", "replace")], Some(("levels.json", "https://evil.example/levels.json"))),
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(text(&bad[0]).contains("did not come from Discord"));
    let none = bot.on_form(&form(&[("source", "file")], None), &|_| None, &mut |lo, _| lo);
    assert!(text(&none[0]).contains("Add the export file"));
    // applying: higher wins unless replacing
    set_xp(&bot, KAI, 5000);
    let rows = levelimport::parse(&format!(r#"{{"players":[{{"id":"{KAI}","xp":300}},{{"id":"{ROWAN}","xp":900}}]}}"#))
        .unwrap();
    let card = text(&Action::Reply { card: levelimport::card(&bot.db, G, "MEE6", Ok(rows.clone()), false) });
    assert!(card.contains("**1** updated") && card.contains("**1** already had"), "{card}");
    assert_eq!((xp(&bot, KAI), xp(&bot, ROWAN)), (5000, 900));
    levelimport::card(&bot.db, G, "MEE6", Ok(rows), true);
    assert_eq!(xp(&bot, KAI), 300);
}

#[test]
fn a_season_ends_announces_the_winners_and_starts_everyone_over() {
    let (_t, bot) = bot();
    let admin = member("900000000000000001", "Admin", ADMINISTRATOR);
    set_xp(&bot, KAI, 5000);
    set_xp(&bot, ROWAN, 900);
    bot.settings.set(G, "community", "seasonRole", &json!("950000000000000001")).unwrap();
    bot.settings.set(G, "community", "seasonChannel", &json!(CH)).unwrap();
    let ask = run(&bot, &admin, "xp", Some("season end"), None);
    assert!(text(&ask[0]).contains("End season 1?"));
    // a member can't press it
    assert!(text(&press(&bot, &member(KAI, "Kai", 0), "lvl:season-end", NOW)[0]).contains("permission"));
    let out = press(&bot, &admin, "lvl:season-end", NOW);
    assert!(text(&out[0]).contains("Season 2 has started"));
    assert!(out.iter().any(|a| matches!(a, Action::Roles { user, add, .. } if user == KAI && add.len() == 1)));
    let posted = out
        .iter()
        .find_map(|a| match a {
            Action::Send { channel, .. } if channel == CH => Some(text(a)),
            _ => None,
        })
        .unwrap();
    assert!(posted.contains("Season 1 is over") && posted.contains(&format!("<@{KAI}>")), "{posted}");
    assert_eq!((xp(&bot, KAI), xp(&bot, ROWAN)), (0, 0));
    let rec = bot.db.get().data_get(G, "community", &format!("user:{KAI}")).unwrap().unwrap();
    assert_eq!(rec["allTimeXp"], 5000);
    let history = text(&run(&bot, &admin, "xp", Some("season history"), None)[0]);
    assert!(history.contains("**Season 2**") && history.contains("**Season 1** · Ended"), "{history}");
    // automatic seasons end on the 1st of the month
    bot.settings.set(G, "community", "seasonEvery", &json!("monthly")).unwrap();
    set_xp(&bot, ROWAN, 50);
    let later = bot.on_tick(NOW + 40 * 86_400_000, &mut |lo, _| lo);
    assert!(later
        .iter()
        .any(|(g, a)| g == G && matches!(a, Action::Send { .. }) && text(a).contains("Season 2 is over")));
}

#[test]
fn prestige_starts_a_member_over_with_a_star() {
    let (_t, bot) = bot();
    let kai = member(KAI, "Kai", 0);
    set_xp(&bot, KAI, xp_for_level(10) + 5);
    // off by default: no button
    assert!(!text(&run(&bot, &kai, "rank", None, None)[0]).contains("lvl:prestige"));
    bot.settings.set(G, "community", "prestigeLevel", &json!(10)).unwrap();
    assert!(text(&run(&bot, &kai, "rank", None, None)[0]).contains(&format!("lvl:prestige:{KAI}")));
    // someone else can't press it
    assert!(
        text(&press(&bot, &member(ROWAN, "Rowan", 0), &format!("lvl:prestige:{KAI}"), NOW)[0]).contains("Only they")
    );
    assert!(text(&press(&bot, &kai, &format!("lvl:prestige:{KAI}"), NOW)[0]).contains("Prestige 1?"));
    assert!(text(&press(&bot, &kai, &format!("lvl:prestige-yes:{KAI}"), NOW)[0]).contains("prestige **1**"));
    assert_eq!(level_of(xp(&bot, KAI)).level, 0);
    let rank = text(&run(&bot, &kai, "rank", None, None)[0]);
    assert!(rank.contains("Prestige 1") && !rank.contains("lvl:prestige"), "{rank}");
    // not again until level 10
    assert!(text(&press(&bot, &kai, &format!("lvl:prestige-yes:{KAI}"), NOW)[0]).contains("at level **10**"));
}

#[test]
fn leaderboard_pages_have_buttons() {
    let (_t, bot) = bot();
    for n in 0..25 {
        set_xp(&bot, &format!("3234567890123456{n:02}"), 1000 + n);
    }
    let kai = member(KAI, "Kai", 0);
    let first = text(&run(&bot, &kai, "leaderboard", None, None)[0]);
    assert!(first.contains("Page 1/3") && first.contains("lvl:page:xp:2"), "{first}");
    let next = text(&press(&bot, &kai, "lvl:page:xp:3", NOW)[0]);
    assert!(next.contains("Page 3/3"), "{next}");
}
