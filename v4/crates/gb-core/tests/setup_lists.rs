//! The dashboard's Roles and counters page changes the same lists as /roles autorole, /roles reactionrole,
//! /server levels reward-add and /server counter, with the same checks.

use gb_core::bot::RoleFacts;
use gb_core::{Action, Bot};
use gb_data::Store;
use serde_json::json;
use std::collections::HashMap;

const G: &str = "700000000000000001";
const FAN: &str = "710000000000000001";
const ADMIN: &str = "710000000000000002";
const HIGH: &str = "710000000000000003";
const CH: &str = "800000000000000001";
const MSG: &str = "900000000000000001";

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let mut roles = HashMap::new();
    roles.insert(FAN.to_string(), RoleFacts { name: "Fan".into(), position: 2, ..Default::default() });
    roles.insert(ADMIN.to_string(), RoleFacts { name: "Admin".into(), position: 3, perms: 8, ..Default::default() });
    roles.insert(HIGH.to_string(), RoleFacts { name: "Owner team".into(), position: 20, ..Default::default() });
    bot.directory.set_role_facts(G, roles, Some(10));
    (tmp, bot)
}
fn said(bot: &Bot, c: serde_json::Value) -> Result<String, String> {
    bot.setup_list_change(G, &c).map(|(s, _)| s)
}

#[test]
fn roles_on_join_are_checked_and_saved_where_the_command_keeps_them() {
    let (_t, bot) = bot();
    assert_eq!(
        said(&bot, json!({ "what": "autoroles_save", "for": "members", "roles": [FAN, FAN] })).unwrap(),
        "Saved. New members get 1 role when they join."
    );
    assert_eq!(bot.setup_lists(G)["autoroles"]["members"], json!([FAN]));
    assert_eq!(bot.db.get().data_get(G, "roles", "autorole:members").unwrap(), Some(json!([FAN])));
    // a role with Administrator, one above the bot, and @everyone are refused
    assert!(said(&bot, json!({ "what": "autoroles_save", "for": "bots", "roles": [ADMIN] }))
        .unwrap_err()
        .contains("powerful"));
    assert!(said(&bot, json!({ "what": "autoroles_save", "for": "bots", "roles": [HIGH] }))
        .unwrap_err()
        .contains("above my highest role"));
    assert!(said(&bot, json!({ "what": "autoroles_save", "for": "bots", "roles": [G] })).is_err());
    assert_eq!(bot.setup_lists(G)["autoroles"]["bots"], json!([]));
    // empty list clears it
    said(&bot, json!({ "what": "autoroles_save", "for": "members", "roles": [] })).unwrap();
    assert_eq!(bot.setup_lists(G)["autoroles"]["members"], json!([]));
}

#[test]
fn level_rewards_are_sorted_replaced_and_removed() {
    let (_t, bot) = bot();
    said(&bot, json!({ "what": "reward_save", "level": 20, "role": FAN })).unwrap();
    assert_eq!(
        said(&bot, json!({ "what": "reward_save", "level": "5", "role": FAN })).unwrap(),
        "Reaching level 5 now gives Fan."
    );
    assert!(said(&bot, json!({ "what": "reward_save", "level": 0, "role": FAN })).is_err());
    assert!(said(&bot, json!({ "what": "reward_save", "level": 201, "role": FAN })).is_err());
    assert!(said(&bot, json!({ "what": "reward_save", "level": 7, "role": ADMIN })).is_err());
    let levels: Vec<i64> =
        bot.setup_lists(G)["rewards"].as_array().unwrap().iter().map(|r| r["level"].as_i64().unwrap()).collect();
    assert_eq!(levels, vec![5, 20]);
    // stored the way /server levels reward-add stores it, so levels hands it out
    assert_eq!(bot.db.get().data_get(G, "community", "reward:0005").unwrap(), Some(json!(FAN)));
    said(&bot, json!({ "what": "reward_remove", "level": 20 })).unwrap();
    assert_eq!(bot.setup_lists(G)["rewards"].as_array().unwrap().len(), 1);
}

#[test]
fn reaction_roles_take_a_message_link_and_react_in_discord() {
    let (_t, bot) = bot();
    let link = format!("https://discord.com/channels/{G}/{CH}/{MSG}");
    let (text, actions) =
        bot.setup_list_change(G, &json!({ "what": "reaction_add", "link": link, "emoji": "🎮", "role": FAN })).unwrap();
    assert_eq!(text, "Reacting with 🎮 on that message now gives Fan.");
    assert!(
        matches!(&actions[..], [Action::React { channel, message, emoji }] if channel == CH && message == MSG && emoji == "🎮")
    );
    // a server emoji is kept by its id, like the command
    let link2 = format!("https://discord.com/channels/{G}/{CH}/{MSG}/");
    bot.setup_list_change(
        G,
        &json!({ "what": "reaction_add", "link": link2, "emoji": "<:pog:123456789012345678>", "role": FAN }),
    )
    .unwrap();
    let list = bot.setup_lists(G)["reaction_roles"].clone();
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["emoji"] == "123456789012345678" && r["custom"] == true && r["channel"] == CH));
    assert_eq!(bot.db.get().data_get(G, "roles", &format!("rr:{MSG}:🎮")).unwrap(), Some(json!(FAN)));
    // wrong links, another server's message, risky roles
    for bad in ["not a link", "https://discord.com/channels/1/2"] {
        assert!(said(&bot, json!({ "what": "reaction_add", "link": bad, "emoji": "🎮", "role": FAN }))
            .unwrap_err()
            .contains("Copy Message Link"));
    }
    let other = format!("https://discord.com/channels/700000000000000009/{CH}/{MSG}");
    assert!(said(&bot, json!({ "what": "reaction_add", "link": other, "emoji": "🎮", "role": FAN }))
        .unwrap_err()
        .contains("another server"));
    assert!(said(&bot, json!({ "what": "reaction_add", "link": link, "emoji": "🎮", "role": ADMIN })).is_err());
    // removing
    said(&bot, json!({ "what": "reaction_remove", "message": MSG, "emoji": "🎮" })).unwrap();
    assert!(said(&bot, json!({ "what": "reaction_remove", "message": MSG, "emoji": "🎮" })).is_err());
    said(&bot, json!({ "what": "reaction_remove", "message": MSG, "emoji": "123456789012345678" })).unwrap();
    assert_eq!(bot.setup_lists(G)["reaction_roles"], json!([]));
    assert_eq!(bot.db.get().data_get(G, "roles", &format!("rrch:{MSG}")).unwrap(), None);
}

#[test]
fn counters_need_a_number_and_rename_right_away() {
    let (_t, bot) = bot();
    assert!(said(&bot, json!({ "what": "counter_save", "channel": CH, "template": "Members" }))
        .unwrap_err()
        .contains("{members}"));
    assert!(said(&bot, json!({ "what": "counter_save", "channel": "x", "template": "{members}" })).is_err());
    let (_, actions) = bot
        .setup_list_change(G, &json!({ "what": "counter_save", "channel": CH, "template": " Members: {members} " }))
        .unwrap();
    assert!(
        matches!(&actions[..], [Action::Counters { items }] if items == &vec![(CH.to_string(), "Members: {members}".to_string())])
    );
    assert_eq!(bot.setup_lists(G)["counters"], json!([{ "channel": CH, "template": "Members: {members}" }]));
    said(&bot, json!({ "what": "counter_remove", "channel": CH })).unwrap();
    assert_eq!(bot.setup_lists(G)["counters"], json!([]));
    assert!(said(&bot, json!({ "what": "nope" })).is_err());
}
