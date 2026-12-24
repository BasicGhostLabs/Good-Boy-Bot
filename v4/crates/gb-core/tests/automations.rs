//! Your own modules: rules built on the dashboard run on messages, joins, reactions, voice and a timer, with checks,
//! and they can't hand out powerful roles, be set off by bots, or run away.

use gb_core::automations::{self, catalog};
use gb_core::bot::RoleFacts;
use gb_core::{Action, Bot, Member, MessageEvent, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const WELCOME: &str = "800000000000000002";
const NEWBIE: &str = "600000000000000001";
const ADMIN: &str = "600000000000000002";
const NOW: i64 = 1_800_000_000_000;

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.db.get().set_module_enabled(G, automations::MODULE, true).unwrap();
    bot.db.get().set_module_enabled(G, "economy", true).unwrap();
    let mut roles = std::collections::HashMap::new();
    roles.insert(NEWBIE.to_string(), RoleFacts { name: "Newbie".into(), position: 1, perms: 0, ..Default::default() });
    roles.insert(ADMIN.to_string(), RoleFacts { name: "Admins".into(), position: 2, perms: 8, ..Default::default() });
    bot.directory.set_role_facts(G, roles, Some(10));
    (tmp, bot)
}
/// An account made long ago (its id says so).
fn old(n: u8) -> Member {
    Member { id: format!("1000000000000000{n:02}"), name: format!("Old{n}"), ..Default::default() }
}
fn say(bot: &Bot, who: &Member, text: &str, at: i64) -> Vec<Action> {
    bot.on_message(
        &MessageEvent {
            guild: G.into(),
            place: Place::channel(CH),
            author: who.clone(),
            id: format!("9{at}"),
            text: text.into(),
            at_ms: at,
            ..Default::default()
        },
        &mut |lo, _| lo,
    )
}
fn sent(out: &[Action]) -> Vec<(String, String)> {
    out.iter()
        .filter_map(|a| match a {
            Action::SendText { channel, text, .. } => Some((channel.clone(), text.clone())),
            _ => None,
        })
        .collect()
}
fn save(bot: &Bot, m: serde_json::Value) -> Result<i64, String> {
    automations::save(&bot.db, G, &bot.directory, None, &m, "1", NOW)
}

#[test]
fn the_builder_gets_every_list() {
    let c = catalog();
    assert!(c["when"].as_array().unwrap().iter().any(|w| w["kind"] == "join"));
    assert!(c["onlyIf"].as_array().unwrap().iter().any(|w| w["kind"] == "contains"));
    let coins = c["then"].as_array().unwrap().iter().find(|w| w["kind"] == "coins").unwrap();
    assert_eq!(coins["fields"][0]["type"], "number");
    assert_eq!(coins["fields"][0]["min"], -1_000_000);
    assert!(c["words"].as_array().unwrap().iter().any(|w| w["word"] == "{mention}"));
}

#[test]
fn a_message_rule_answers_with_the_members_name() {
    let (_t, bot) = bot();
    save(
        &bot,
        json!({ "name": "Greeter", "rules": [{
        "when": { "kind": "message" },
        "onlyIf": [{ "kind": "contains", "text": "good morning, gm" }],
        "then": [{ "kind": "send", "text": "Morning, {mention}! ☀️" }, { "kind": "react", "emoji": "☀️" }]
    }] }),
    )
    .unwrap();
    let out = say(&bot, &old(1), "GM everyone", NOW);
    assert_eq!(sent(&out), vec![(CH.to_string(), "Morning, <@100000000000000001>! ☀️".to_string())]);
    assert!(out.iter().any(|a| matches!(a, Action::React { emoji, .. } if emoji == "☀️")));
    // only whole words count, and other messages do nothing
    assert!(sent(&say(&bot, &old(1), "programming is fun", NOW + 1)).is_empty());
    // bots never set rules off
    let mut b = old(2);
    b.bot = true;
    assert!(sent(&say(&bot, &b, "gm", NOW + 2)).is_empty());
    // a module that is off does nothing
    automations::set_on(&bot.db, G, 1, false).unwrap();
    assert!(sent(&say(&bot, &old(1), "gm", NOW + 3)).is_empty());
}

#[test]
fn new_accounts_get_a_role_and_a_hello_when_they_join() {
    let (_t, bot) = bot();
    save(&bot, json!({ "name": "New here", "rules": [{
        "when": { "kind": "join" },
        "onlyIf": [{ "kind": "new_account", "days": 7 }],
        "then": [{ "kind": "give_role", "role": NEWBIE }, { "kind": "send", "text": "Welcome to {server}, {user}!", "channel": WELCOME }]
    }] })).unwrap();
    // joined events use the real clock, so the fresh account is made relative to it
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let young = Member {
        id: (((now - 1_420_070_400_000 - 3_600_000) as u64) << 22).to_string(),
        name: "Fresh".into(),
        ..Default::default()
    };
    let out = bot.on_member(G, &young, true);
    assert!(out.iter().any(|a| matches!(a, Action::Roles { add, .. } if add == &vec![NEWBIE.to_string()])));
    assert!(sent(&out).contains(&(WELCOME.to_string(), "Welcome to Ghost Town, Fresh!".to_string())));
    let out = bot.on_member(G, &old(3), true);
    assert!(!out.iter().any(|a| matches!(a, Action::Roles { add, .. } if add.contains(&NEWBIE.to_string()))));
}

#[test]
fn powerful_roles_and_mistakes_are_refused_when_saving() {
    let (_t, bot) = bot();
    let rule =
        |then: serde_json::Value| json!({ "name": "X", "rules": [{ "when": { "kind": "join" }, "then": [then] }] });
    assert!(save(&bot, rule(json!({ "kind": "give_role", "role": ADMIN })))
        .unwrap_err()
        .contains("powerful permissions"));
    assert!(save(&bot, rule(json!({ "kind": "give_role", "role": G }))).unwrap_err().contains("@everyone"));
    assert!(save(&bot, rule(json!({ "kind": "delete" }))).unwrap_err().contains("doesn't work with"));
    assert!(save(&bot, rule(json!({ "kind": "send", "text": "" }))).unwrap_err().contains("Fill in"));
    assert!(save(&bot, rule(json!({ "kind": "timeout", "minutes": 99999 })))
        .unwrap_err()
        .contains("doesn't work with"));
    assert!(save(&bot, json!({ "name": "", "rules": [] })).unwrap_err().contains("name"));
    assert!(save(&bot, json!({ "name": "Y", "rules": [{ "when": { "kind": "every", "hours": 2 }, "then": [{ "kind": "send", "text": "hi" }] }] }))
        .unwrap_err()
        .contains("pick where"));
    // names are kept apart
    save(&bot, rule(json!({ "kind": "give_role", "role": NEWBIE }))).unwrap();
    assert!(save(&bot, rule(json!({ "kind": "give_role", "role": NEWBIE })))
        .unwrap_err()
        .contains("already has that name"));
}

#[test]
fn a_role_that_gains_powers_later_is_not_handed_out() {
    let (_t, bot) = bot();
    save(&bot, json!({ "name": "Role", "rules": [{ "when": { "kind": "message" }, "then": [{ "kind": "give_role", "role": NEWBIE }] }] })).unwrap();
    assert!(say(&bot, &old(1), "hi", NOW).iter().any(|a| matches!(a, Action::Roles { .. })));
    bot.directory.put_role_facts(G, NEWBIE, Some(RoleFacts { name: "Newbie".into(), perms: 8, ..Default::default() }));
    assert!(!say(&bot, &old(1), "hi", NOW + 1).iter().any(|a| matches!(a, Action::Roles { .. })));
}

#[test]
fn cooldowns_and_the_per_minute_limit_keep_rules_calm() {
    let (_t, bot) = bot();
    save(
        &bot,
        json!({ "name": "Calm", "rules": [{
        "when": { "kind": "message" },
        "onlyIf": [{ "kind": "cooldown", "minutes": 5 }],
        "then": [{ "kind": "send", "text": "hi {user}" }]
    }] }),
    )
    .unwrap();
    let a = old(1);
    assert_eq!(sent(&say(&bot, &a, "x", NOW)).len(), 1);
    assert!(sent(&say(&bot, &a, "x", NOW + 60_000)).is_empty());
    assert_eq!(sent(&say(&bot, &old(2), "x", NOW + 60_000)).len(), 1, "the cooldown is for each member");
    assert_eq!(sent(&say(&bot, &a, "x", NOW + 6 * 60_000)).len(), 1);
    // without a cooldown, a rule still runs at most 20 times a minute
    save(&bot, json!({ "name": "Busy", "rules": [{ "when": { "kind": "message" }, "then": [{ "kind": "send", "text": "busy" }] }] })).unwrap();
    let t = NOW + 3_600_000;
    let busy = (0..30).filter(|i| sent(&say(&bot, &old(3), "x", t + i)).iter().any(|(_, x)| x == "busy")).count();
    assert_eq!(busy, automations::PER_MINUTE as usize);
}

#[test]
fn mentions_of_everyone_in_a_message_never_ping() {
    let (_t, bot) = bot();
    save(&bot, json!({ "name": "Echo", "rules": [{ "when": { "kind": "message" }, "onlyIf": [{ "kind": "starts_with", "text": "!echo" }], "then": [{ "kind": "send", "text": "{message}" }] }] })).unwrap();
    let out = say(&bot, &old(1), "!echo @everyone hi", NOW);
    let (_, text) = &sent(&out)[0];
    assert!(!text.contains("@everyone"));
    assert!(out
        .iter()
        .any(|a| matches!(a, Action::SendText { ping, roles, .. } if ping == &vec![old(1).id] && roles.is_empty())));
}

#[test]
fn reactions_voice_coins_and_timed_rules() {
    let (_t, bot) = bot();
    save(&bot, json!({ "name": "Stars", "rules": [
        { "when": { "kind": "reaction", "emoji": "<:paw:123456789012345678>" }, "then": [{ "kind": "coins", "amount": 50 }] },
        { "when": { "kind": "voice_join", "channel": WELCOME }, "then": [{ "kind": "send", "text": "{user} hopped in {channel}", "channel": CH }] },
        { "when": { "kind": "every", "hours": 2 }, "then": [{ "kind": "send", "text": "Drink some water!", "channel": CH }] }
    ] })).unwrap();
    let who = old(4);
    let coins = |b: &Bot| b.db.get().wallet(G, &who.id, None, 0).unwrap().coins;
    bot.on_reaction(G, "55", "paw:123456789012345678", &who.id, true);
    let first = coins(&bot);
    bot.on_reaction(G, "55", "👍", &who.id, true);
    assert_eq!(coins(&bot), first);
    bot.on_reaction(G, "56", "paw:123456789012345678", &who.id, true);
    assert_eq!(coins(&bot), first + 50);
    let out = bot.on_voice(G, &who, Some(WELCOME), false);
    assert!(sent(&out).contains(&(CH.to_string(), format!("Old4 hopped in <#{WELCOME}>"))));
    // the timer starts the first time it's seen, then runs every 2 hours
    let water = |out: Vec<(String, Action)>| {
        out.iter().filter(|(_, a)| matches!(a, Action::SendText { text, .. } if text == "Drink some water!")).count()
    };
    assert_eq!(water(bot.on_tick(NOW, &mut |lo, _| lo)), 0);
    assert_eq!(water(bot.on_tick(NOW + 3_600_000, &mut |lo, _| lo)), 0);
    assert_eq!(water(bot.on_tick(NOW + 7_200_000, &mut |lo, _| lo)), 1);
    assert_eq!(water(bot.on_tick(NOW + 7_300_000, &mut |lo, _| lo)), 0);
}
