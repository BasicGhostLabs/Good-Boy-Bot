//! The dashboard's member list: grouped by rank, and changes checked against the person's own Discord rights.

use gb_core::bot::RoleFacts;
use gb_core::members::Caller;
use gb_core::{Action, Bot, Member};
use gb_data::Store;
use std::collections::HashMap;

const G: &str = "700000000000000001";
const OWNER: &str = "900000000000000100";
const ME: &str = "300000000000000001";
const MOD: &str = "600000000000000010";
const HELPER: &str = "600000000000000011";
const BIG: &str = "600000000000000012";
const BOT_ROLE: &str = "600000000000000013";

fn role(name: &str, position: i64, perms: u64) -> RoleFacts {
    RoleFacts { name: name.into(), position, managed: false, perms, mentionable: false, color: 0 }
}
fn person(id: &str, name: &str, roles: &[&str]) -> Member {
    Member {
        id: id.into(),
        name: name.into(),
        roles: roles.iter().map(|r| r.to_string()).collect(),
        ..Default::default()
    }
}
fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.directory.set_me(ME);
    let mod_perms = 1u64 << 40 | 1 << 1 | 1 << 27;
    let facts: HashMap<String, RoleFacts> = [
        (MOD.to_string(), role("Mod", 5, mod_perms)),
        (HELPER.to_string(), role("Helper", 2, 0)),
        (BIG.to_string(), role("Big", 20, 1 << 3)),
        (BOT_ROLE.to_string(), RoleFacts { managed: true, ..role("Good Boy", 10, 1 << 3) }),
    ]
    .into_iter()
    .collect();
    bot.directory.set_role_facts(G, facts, Some(10));
    bot.directory.set_my_roles(G, vec![BOT_ROLE.into()]);
    bot.directory.set_powers(
        G,
        OWNER,
        0,
        [(MOD.to_string(), mod_perms), (BIG.to_string(), 1u64 << 3)].into_iter().collect(),
    );
    bot.db.get().set_module_enabled(G, "moderation", true).unwrap();
    bot.roster_seed(
        G,
        &[
            person(OWNER, "Olive", &[]),
            person("900000000000000001", "Mo", &[MOD]),
            person("900000000000000002", "Kai", &[HELPER]),
            person("900000000000000003", "Bigwig", &[BIG]),
            person("900000000000000004", "Ana", &[]),
            Member { bot: true, ..person("300000000000000099", "Other Bot", &[]) },
        ],
    );
    (tmp, bot)
}

#[test]
fn the_list_puts_staff_first_and_says_what_you_may_do() {
    let (_tmp, bot) = bot();
    let v = bot.members_list(G, "", "all", 0, Caller::User("900000000000000001")).unwrap();
    let ranks: Vec<&str> = v["members"].as_array().unwrap().iter().map(|m| m["rank"].as_str().unwrap()).collect();
    assert_eq!(ranks, ["owner", "admin", "mod", "member", "member", "bot"], "{v}");
    assert_eq!(v["you"]["kick"], true);
    assert_eq!(v["you"]["ban"], false);
    let staff = bot.members_list(G, "", "staff", 0, Caller::User("900000000000000001")).unwrap();
    assert_eq!(staff["members"].as_array().unwrap().len(), 3);
    let found = bot.members_list(G, "ka", "all", 0, Caller::User("900000000000000001")).unwrap();
    assert_eq!(found["members"][0]["name"], "Kai");
    assert!(bot.members_list(G, "", "all", 0, Caller::User("999999999999999999")).is_err(), "strangers get nothing");
}

#[test]
fn changes_follow_your_own_discord_rights() {
    let (_tmp, bot) = bot();
    let mo = Caller::User("900000000000000001");
    // a mod can kick a member: it goes through /kick, so it becomes a case marked from the dashboard
    let (acts, said) = bot.member_punish(G, mo, "900000000000000002", "kick", 0, "spam", 0).unwrap();
    assert!(acts.iter().any(|a| matches!(a, Action::Kick { user, reason, .. } if user == "900000000000000002" && reason.contains("from the dashboard"))), "{acts:?}");
    assert_eq!(said, "Kicked Kai.");
    // but not ban without Ban Members
    assert!(bot.member_punish(G, mo, "900000000000000002", "ban", 0, "", 0).unwrap_err().contains("Ban Members"));
    // nor touch someone above them, the owner, or themselves
    assert!(bot.member_punish(G, mo, "900000000000000003", "timeout", 10, "", 0).unwrap_err().contains("above yours"));
    assert!(bot.member_punish(G, mo, OWNER, "timeout", 10, "", 0).unwrap_err().contains("server owner"));
    assert!(bot.member_nick(G, mo, "900000000000000001", "x").unwrap_err().contains("yourself"));
    // nicknames and timeouts
    let (acts, _) = bot.member_nick(G, mo, "900000000000000002", "Kai the Brave").unwrap();
    assert!(matches!(&acts[0], Action::Nick { nick: Some(n), .. } if n == "Kai the Brave"));
    let (acts, said) = bot.member_punish(G, mo, "900000000000000004", "timeout", 60, "calm down", 0).unwrap();
    assert!(acts.iter().any(|a| matches!(a, Action::Timeout { until_ms: Some(_), .. })), "{acts:?}");
    assert!(said.contains("60 minutes"), "{said}");
    // roles need Manage Roles; the owner of the bot acts with Good Boy's rights, below its role only
    assert!(bot.member_role(G, mo, "900000000000000004", HELPER, true).unwrap_err().contains("Manage Roles"));
    let (acts, _) = bot.member_role(G, Caller::Owner, "900000000000000004", HELPER, true).unwrap();
    assert!(matches!(&acts[0], Action::Roles { add, .. } if add == &vec![HELPER.to_string()]));
    assert!(bot
        .member_role(G, Caller::Owner, "900000000000000004", BIG, true)
        .unwrap_err()
        .contains("above Good Boy's"));
    assert!(bot
        .member_role(G, Caller::Owner, "900000000000000004", BOT_ROLE, true)
        .unwrap_err()
        .contains("belongs to a bot"));
    // the server owner can ban
    let (acts, _) = bot.member_punish(G, Caller::User(OWNER), "900000000000000002", "ban", 0, "", 1).unwrap();
    assert!(acts.iter().any(|a| matches!(a, Action::Ban { delete_days: 1, .. })), "{acts:?}");
}
