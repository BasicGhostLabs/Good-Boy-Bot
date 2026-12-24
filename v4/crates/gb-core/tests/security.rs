//! The security check-up, alerts when dangerous permissions are handed out, the automatic lockdown and the panic
//! button.

use gb_core::bot::{GuildFacts, RoleFacts};
use gb_core::guard::PermChange;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, Member, Place};
use gb_data::Store;
use std::collections::HashMap;

const G: &str = "700000000000000001";
const OWNER: &str = "900000000000000100";
const ME: &str = "300000000000000001";
const MOD_ROLE: &str = "600000000000000010";
const ADMIN_ROLE: &str = "600000000000000012";
const LOG: &str = "800000000000000050";
const NOW: i64 = 1_800_000_000_000;

fn role(name: &str, position: i64, perms: u64) -> RoleFacts {
    RoleFacts { name: name.into(), position, managed: false, perms, mentionable: false, color: 0 }
}
fn bot(everyone: u64) -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.directory.set_me(ME);
    let facts: HashMap<String, RoleFacts> = [
        (G.to_string(), role("@everyone", 0, everyone)),
        (MOD_ROLE.to_string(), role("Mod", 5, 1 << 1 | 1 << 13)),
        (ADMIN_ROLE.to_string(), role("Boss", 12, 1 << 3)),
    ]
    .into_iter()
    .collect();
    bot.directory.set_role_facts(G, facts, Some(10));
    bot.directory.set_powers(G, OWNER, everyone, [(MOD_ROLE.to_string(), 1u64 << 1 | 1 << 13)].into_iter().collect());
    bot.directory.set_guild_facts(
        G,
        GuildFacts { verification: 1, content_filter: 0, mfa: 0, known: true, ..Default::default() },
    );
    (tmp, bot)
}
fn admin() -> Member {
    Member { id: "900000000000000009".into(), perms: gb_core::perms::ADMINISTRATOR, ..Default::default() }
}
fn command(bot: &Bot, who: &Member, sub: &str, args: &[(&str, &str)]) -> Vec<Action> {
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel("800000000000000009"),
            member: who.clone(),
            name: "security".into(),
            sub: Some(sub.into()),
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn press(bot: &Bot, who: &Member, id: &str) -> Vec<Action> {
    bot.on_button(
        &ButtonEvent {
            guild: G.into(),
            place: Place::channel(LOG),
            member: who.clone(),
            id: id.into(),
            at_ms: NOW + 1000,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn text(out: &[Action]) -> String {
    format!("{out:?}")
}
fn set(bot: &Bot, key: &str, v: serde_json::Value) {
    bot.settings.set(G, "moderation", key, &v).unwrap();
}

#[test]
fn the_check_up_finds_problems_and_fixes_them() {
    // @everyone can ping everyone and manage roles: the worst problem, first
    let (_tmp, bot) = bot(1 << 17 | 1 << 28 | 1 << 10);
    let out = command(&bot, &admin(), "check", &[]);
    let t = text(&out);
    assert!(t.contains("Security check-up"), "{t}");
    assert!(t.contains("@everyone (every member) can manage roles and ping @everyone"), "{t}");
    assert!(t.contains("Anti-nuke is off"), "{t}");
    assert!(t.contains("Brand-new accounts can talk"), "{t}");
    assert!(t.contains("two-factor"), "{t}");
    assert!(t.contains("above Good Boy's"), "the admin role above the bot is named: {t}");
    assert!(t.contains("Needs work"), "{t}");
    let Some(Action::Reply { card }) = out.first() else { panic!() };
    assert!(card.private);
    assert!(card.buttons.iter().any(|b| b.id == "sec:fix:everyone"));
    card.check().unwrap();

    // members can't run it
    let member = Member { id: "900000000000000001".into(), ..Default::default() };
    assert!(text(&command(&bot, &member, "check", &[])).contains("Only admins"));

    // the @everyone fix keeps the harmless bits (send messages) and takes the risky ones
    let out = press(&bot, &admin(), "sec:fix:everyone");
    assert!(
        out.iter().any(|a| matches!(a, Action::RolePerms { role, perms, .. } if role == G && *perms == 1 << 10)),
        "{out:?}"
    );
    // setting fixes change the setting itself
    press(&bot, &admin(), "sec:fix:antinuke");
    assert!(bot.settings.bool(G, "moderation", "antiNuke"));
    let out = press(&bot, &admin(), "sec:fix:verify");
    assert!(out.iter().any(|a| matches!(a, Action::GuildSafety { verification: Some(2), .. })));
    let out = press(&bot, &admin(), "sec:fix:backup");
    assert!(out.iter().any(|a| matches!(a, Action::Backup { id: None, .. })));
    assert!(bot.db.get().module_enabled(G, "backup").unwrap());
    // a member pressing a fix button is refused
    assert!(text(&press(&bot, &member, "sec:fix:raid")).contains("Only admins"));
    assert!(!bot.settings.bool(G, "moderation", "raidProtection"));
}

#[test]
fn a_well_set_up_server_scores_well() {
    let (_tmp, bot) = bot(1 << 10 | 1 << 11);
    bot.directory.set_role_facts(
        G,
        [(G.to_string(), role("@everyone", 0, 1 << 10)), (MOD_ROLE.to_string(), role("Mod", 5, 1 << 1))]
            .into_iter()
            .collect(),
        Some(10),
    );
    bot.directory.set_guild_facts(
        G,
        GuildFacts { verification: 2, content_filter: 2, mfa: 1, known: true, ..Default::default() },
    );
    for (k, v) in [
        ("antiNuke", serde_json::json!(true)),
        ("raidProtection", serde_json::json!(true)),
        ("autoLockdown", serde_json::json!("both")),
        ("logChannel", serde_json::json!(LOG)),
    ] {
        set(&bot, k, v);
    }
    let out = press(&bot, &admin(), "sec:fix:backup");
    assert!(!out.is_empty());
    bot.db.get().backup_save(G, NOW - 1000, "x", "{}", 1, 1).unwrap();
    let t = text(&command(&bot, &admin(), "check", &[]));
    assert!(t.contains("Well protected"), "{t}");
    assert!(t.contains("100 out of 100"), "{t}");
}

#[test]
fn handing_out_admin_is_reported_and_can_be_undone() {
    let (_tmp, bot) = bot(1 << 10);
    set(&bot, "logChannel", serde_json::json!(LOG));
    let mo = "900000000000000002";
    // a role was given Administrator
    let out = bot.on_perm_change(
        G,
        mo,
        &[],
        PermChange::RolePerms { role: MOD_ROLE.into(), old: 1 << 1, new: 1 << 1 | 1 << 3 },
        NOW,
    );
    let t = text(&out);
    assert!(t.contains("Dangerous permissions given") && t.contains("do anything (Administrator)"), "{t}");
    assert!(t.contains("pa:undo:1"), "{t}");
    // a harmless change says nothing
    assert!(bot
        .on_perm_change(G, mo, &[], PermChange::RolePerms { role: MOD_ROLE.into(), old: 0, new: 1 << 10 }, NOW)
        .is_empty());
    // whoever made the change can't wave it through
    assert!(text(&press(
        &bot,
        &Member { id: mo.into(), perms: gb_core::perms::ADMINISTRATOR, ..Default::default() },
        "pa:ok:1"
    ))
    .contains("Someone else"));
    // another admin undoes it: the old permissions come back
    let out = press(&bot, &admin(), "pa:undo:1");
    assert!(out.iter().any(|a| matches!(a, Action::RolePerms { role, perms: 2, .. } if role == MOD_ROLE)), "{out:?}");
    assert!(text(&press(&bot, &admin(), "pa:undo:1")).contains("too old"), "only once");

    // giving someone an admin role
    let out = bot.on_perm_change(
        G,
        mo,
        &[],
        PermChange::RoleGiven { user: "900000000000000003".into(), roles: vec![ADMIN_ROLE.into()] },
        NOW,
    );
    assert!(text(&out).contains("pa:undo:2"));
    let out = press(&bot, &admin(), "pa:undo:2");
    assert!(
        out.iter().any(|a| matches!(a, Action::Roles { remove, .. } if remove == &vec![ADMIN_ROLE.to_string()])),
        "{out:?}"
    );

    // undo mode puts it back straight away, unless it was the owner
    set(&bot, "permAlerts", serde_json::json!("undo"));
    let out = bot.on_perm_change(G, mo, &[], PermChange::BotAdded { bot: "300000000000000077".into() }, NOW);
    assert!(out.iter().any(|a| matches!(a, Action::Kick { user, .. } if user == "300000000000000077")), "{out:?}");
    assert!(text(&out).contains("Put it back"));
    let out = bot.on_perm_change(
        G,
        OWNER,
        &[],
        PermChange::RoleGiven { user: "900000000000000004".into(), roles: vec![ADMIN_ROLE.into()] },
        NOW,
    );
    assert!(!out.iter().any(|a| matches!(a, Action::Roles { .. })), "the owner's change is only reported: {out:?}");
    assert!(text(&out).contains("account may be stolen"));
    // Good Boy's own changes and "off" are quiet
    assert!(bot.on_perm_change(G, ME, &[], PermChange::BotAdded { bot: "1".into() }, NOW).is_empty());
    set(&bot, "permAlerts", serde_json::json!("off"));
    assert!(bot.on_perm_change(G, mo, &[], PermChange::BotAdded { bot: "1".into() }, NOW).is_empty());
}

#[test]
fn anti_nuke_locks_the_server_and_it_opens_again_on_its_own() {
    let (_tmp, bot) = bot(1 << 10);
    set(&bot, "antiNuke", serde_json::json!(true));
    set(&bot, "nukeAction", serde_json::json!("alert"));
    let bad = "900000000000000005";
    let mut out = Vec::new();
    for i in 0..3 {
        out = bot.on_destructive(G, bad, &[], ME, NOW + i);
    }
    assert!(out.iter().any(|a| matches!(a, Action::Lockdown { on: true, .. })), "{out:?}");
    assert!(out.iter().any(|a| matches!(a, Action::Snapshot { .. })));
    // 30 minutes later the tick opens it again
    assert!(!bot.on_tick(NOW + 29 * 60_000, &mut |lo, _| lo).iter().any(|(_, a)| matches!(a, Action::Lockdown { .. })));
    let later = bot.on_tick(NOW + 31 * 60_000, &mut |lo, _| lo);
    assert!(later.iter().any(|(g, a)| g == G && matches!(a, Action::Lockdown { on: false, .. })), "{later:?}");
}

#[test]
fn raids_lock_the_server_only_when_asked() {
    for (mode, locks) in [("nuke", false), ("raid", true), ("both", true), ("off", false)] {
        let (_tmp, bot) = bot(1 << 10);
        set(&bot, "raidProtection", serde_json::json!(true));
        set(&bot, "raidJoinThreshold", serde_json::json!(3));
        set(&bot, "autoLockdown", serde_json::json!(mode));
        set(&bot, "logChannel", serde_json::json!(LOG));
        let all: Vec<Action> = (0..4u64)
            .flat_map(|i| bot.on_member(G, &Member { id: format!("90000000000001{i:04}"), ..Default::default() }, true))
            .collect();
        assert!(text(&all).contains("Possible raid"), "{mode}");
        assert_eq!(all.iter().any(|a| matches!(a, Action::Lockdown { on: true, .. })), locks, "{mode}: {all:?}");
    }
}

#[test]
fn the_panic_button_locks_everything_and_calm_undoes_it() {
    let (_tmp, bot) = bot(1 << 10);
    let member = Member { id: "900000000000000001".into(), ..Default::default() };
    assert!(text(&command(&bot, &member, "panic", &[])).contains("Only moderators"));
    let out = command(&bot, &admin(), "panic", &[("reason", "the owner got hacked")]);
    assert!(out.iter().any(|a| matches!(a, Action::Lockdown { on: true, scope, .. } if scope == "all")), "{out:?}");
    assert!(out.iter().any(|a| matches!(a, Action::PauseInvites { hours: 24, .. })));
    assert!(out.iter().any(|a| matches!(a, Action::Snapshot { .. })));
    assert!(text(&out).contains("Panic button pressed"));
    // pressing it twice doesn't lock twice
    let again = command(&bot, &admin(), "panic", &[]);
    assert!(!again.iter().any(|a| matches!(a, Action::Lockdown { .. })));
    let out = command(&bot, &admin(), "calm", &[]);
    assert!(out.iter().any(|a| matches!(a, Action::Lockdown { on: false, .. })), "{out:?}");
    assert!(out.iter().any(|a| matches!(a, Action::PauseInvites { hours: 0, .. })));
    assert!(text(&command(&bot, &admin(), "calm", &[])).contains("Nothing to calm"));
}

fn why(bot: &Bot, who: &Member, args: &[(&str, &str)], target: Option<Member>) -> String {
    let out = bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel("800000000000000009"),
            member: who.clone(),
            name: "server".into(),
            sub: Some("why".into()),
            target,
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    text(&out)
}

#[test]
fn why_says_what_is_stopping_a_command() {
    let (_tmp, bot) = bot(1 << 10);
    let kai = Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() };
    // a module that is off
    bot.db.get().set_module_enabled(G, "member-management", false).unwrap();
    let t = why(&bot, &kai, &[("what", "/me birthday")], None);
    assert!(t.contains("Most likely") && t.contains("turned off in this server"), "{t}");
    // on, but switched off in this channel
    bot.db.get().set_module_enabled(G, "member-management", true).unwrap();
    bot.settings.set_off_channels(G, "member-management", &["800000000000000009".into()]).unwrap();
    let t = why(&bot, &kai, &[("what", "birthday")], None);
    assert!(t.contains("switched off in <#800000000000000009>"), "{t}");
    // in another channel it's fine
    let t = why(&bot, &kai, &[("what", "birthday"), ("channel", "800000000000000001")], None);
    assert!(t.contains("Everything Good Boy can check looks fine"), "{t}");
    // a permission the member lacks
    let t = why(&bot, &kai, &[("what", "/mod ban")], None);
    assert!(t.contains("can't") && t.contains("Access page"), "{t}");
    // members can't check others; staff can
    assert!(why(&bot, &kai, &[("what", "ban")], Some(admin())).contains("Only staff"));
    let t = why(&bot, &admin(), &[("what", "ban")], Some(kai.clone()));
    assert!(t.contains("<@900000000000000001> can't"), "{t}");
    // unknown things
    assert!(why(&bot, &kai, &[("what", "flibber")], None).contains("couldn't find"));
}
