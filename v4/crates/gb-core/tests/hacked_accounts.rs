//! Hacked accounts: the same scam in many channels is removed, the account is locked (when Discord allows it), and
//! staff can undo it. And lockdown covers voice.

use gb_core::bot::RoleFacts;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, Member, MessageEvent, Place};
use gb_data::Store;
use std::collections::HashMap;

const G: &str = "700000000000000001";
const OWNER: &str = "900000000000000100";
const MOD_ROLE: &str = "600000000000000010";
const FUN_ROLE: &str = "600000000000000011";
const NOW: i64 = 1_800_000_000_000;

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.directory.set_me("300000000000000001");
    let role = |name: &str, position: i64, perms: u64| RoleFacts {
        name: name.into(),
        position,
        managed: false,
        perms,
        mentionable: false,
        color: 0,
    };
    let facts: HashMap<String, RoleFacts> =
        [(MOD_ROLE.to_string(), role("Mod", 5, 1 << 1 | 1 << 13)), (FUN_ROLE.to_string(), role("Fun", 2, 0))]
            .into_iter()
            .collect();
    bot.directory.set_role_facts(G, facts, Some(10));
    bot.directory.set_powers(G, OWNER, 0, [(MOD_ROLE.to_string(), 1u64 << 1 | 1 << 13)].into_iter().collect());
    (tmp, bot)
}
fn post(bot: &Bot, who: &Member, channel: &str, id: &str, text: &str, at: i64) -> Vec<Action> {
    bot.on_message(
        &MessageEvent {
            guild: G.into(),
            place: Place::channel(channel),
            author: who.clone(),
            id: id.into(),
            text: text.into(),
            at_ms: at,
            ..Default::default()
        },
        &mut |lo, _| lo,
    )
}
fn kinds(out: &[Action]) -> String {
    format!("{out:?}")
}
const SCAM: &str = "@everyone free nitro for everyone, claim your gift https://dlscord-gift.com/claim";
const LINK: &str = "check out my new video https://youtube.com/watch?v=abc";

#[test]
fn a_member_spamming_a_link_everywhere_is_locked_and_can_be_let_back() {
    let (_tmp, bot) = bot();
    let kai = Member {
        id: "900000000000000001".into(),
        name: "Kai".into(),
        roles: vec![MOD_ROLE.into(), FUN_ROLE.into()],
        ..Default::default()
    };
    // the same link in two channels is fine (staff need more), plain chat never counts
    let kai_member = Member { roles: vec![FUN_ROLE.into()], ..kai.clone() };
    assert!(!kinds(&post(&bot, &kai_member, "800000000000000001", "1", LINK, NOW)).contains("looks hacked"));
    assert!(!kinds(&post(&bot, &kai_member, "800000000000000002", "2", LINK, NOW + 1000)).contains("looks hacked"));
    let out = post(&bot, &kai_member, "800000000000000003", "3", LINK, NOW + 2000);
    let k = kinds(&out);
    assert!(k.contains("looks hacked"), "{k}");
    assert_eq!(out.iter().filter(|a| matches!(a, Action::Delete { .. })).count(), 3, "all three removed");
    assert!(out.iter().any(|a| matches!(a, Action::Timeout { until_ms: Some(_), .. })));
    assert!(out.iter().any(|a| matches!(a, Action::Dm { .. })));
    // while held, anything new is removed straight away
    let out = post(&bot, &kai_member, "800000000000000004", "4", "hello", NOW + 3000);
    assert!(matches!(out.as_slice(), [Action::Delete { .. }]), "{out:?}");

    // staff press "it's safe": the timeout is lifted and posting works again
    let staff = Member { id: "900000000000000009".into(), perms: gb_core::perms::ADMINISTRATOR, ..Default::default() };
    let press = |who: &Member, id: &str| {
        bot.on_button(
            &ButtonEvent {
                guild: G.into(),
                place: Place::channel("800000000000000009"),
                member: who.clone(),
                id: id.into(),
                at_ms: NOW + 4000,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    assert!(kinds(&press(&kai_member, &format!("hk:safe:{}", kai.id))).contains("permission"), "members can't undo it");
    let out = press(&staff, &format!("hk:safe:{}", kai.id));
    assert!(out.iter().any(|a| matches!(a, Action::Timeout { until_ms: None, .. })), "{out:?}");
    assert!(!kinds(&post(&bot, &kai_member, "800000000000000004", "5", "hello again", NOW + 5000)).contains("Delete"));
}

#[test]
fn a_mod_account_loses_its_dangerous_roles_and_gets_them_back() {
    let (_tmp, bot) = bot();
    let modr = Member {
        id: "900000000000000002".into(),
        name: "Mo".into(),
        roles: vec![MOD_ROLE.into(), FUN_ROLE.into()],
        ..Default::default()
    };
    // a mod posting the same normal link in 3 channels is an announcement, not a hack
    for (i, c) in ["1", "2", "3"].iter().enumerate() {
        assert!(!kinds(&post(&bot, &modr, &format!("80000000000000000{c}"), &format!("a{i}"), LINK, NOW + i as i64))
            .contains("looks hacked"));
    }
    // a scam in 3 channels is
    let mut last = Vec::new();
    for (i, c) in ["4", "5", "6"].iter().enumerate() {
        last = post(&bot, &modr, &format!("80000000000000000{c}"), &format!("b{i}"), SCAM, NOW + 10_000 + i as i64);
    }
    let Some(Action::Roles { remove, .. }) = last.iter().find(|a| matches!(a, Action::Roles { .. })) else {
        panic!("{last:?}")
    };
    assert_eq!(remove, &vec![MOD_ROLE.to_string()], "only the dangerous role");
    let staff = Member { id: "900000000000000009".into(), perms: gb_core::perms::ADMINISTRATOR, ..Default::default() };
    let out = bot.on_button(
        &ButtonEvent {
            guild: G.into(),
            place: Place::channel("800000000000000009"),
            member: staff,
            id: format!("hk:safe:{}", modr.id),
            at_ms: NOW + 20_000,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(
        out.iter().any(|a| matches!(a, Action::Roles { add, .. } if add == &vec![MOD_ROLE.to_string()])),
        "{out:?}"
    );
}

#[test]
fn the_owner_is_cleaned_up_after_but_never_locked() {
    let (_tmp, bot) = bot();
    let owner = Member { id: OWNER.into(), name: "Boss".into(), ..Default::default() };
    let mut last = Vec::new();
    for (i, c) in ["1", "2", "3"].iter().enumerate() {
        last = post(&bot, &owner, &format!("80000000000000000{c}"), &format!("o{i}"), SCAM, NOW + i as i64);
    }
    let k = kinds(&last);
    assert!(k.contains("owner's account is the one posting"), "{k}");
    assert!(!last.iter().any(|a| matches!(a, Action::Timeout { .. } | Action::Roles { .. } | Action::Ban { .. })));
    assert_eq!(last.iter().filter(|a| matches!(a, Action::Delete { .. })).count(), 3);
    assert!(matches!(
        post(&bot, &owner, "800000000000000001", "o9", "more scam", NOW + 5).as_slice(),
        [Action::Delete { .. }]
    ));
}

#[test]
fn it_can_be_turned_off() {
    let (_tmp, bot) = bot();
    bot.settings.set(G, "moderation", "hackedAction", &serde_json::json!("off")).unwrap();
    let kai = Member { id: "900000000000000001".into(), ..Default::default() };
    for (i, c) in ["1", "2", "3", "4"].iter().enumerate() {
        assert!(!kinds(&post(&bot, &kai, &format!("80000000000000000{c}"), &format!("{i}"), LINK, NOW + i as i64))
            .contains("looks hacked"));
    }
}

#[test]
fn lockdown_covers_voice() {
    let (_tmp, bot) = bot();
    let staff = Member { id: "900000000000000009".into(), perms: gb_core::perms::ADMINISTRATOR, ..Default::default() };
    let run = |args: &[(&str, &str)], sub: &str| {
        bot.on_command(
            &CommandEvent {
                guild: G.into(),
                place: Place::channel("800000000000000009"),
                member: staff.clone(),
                name: "lockdown".into(),
                sub: Some(sub.into()),
                args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
                at_ms: NOW,
                ..Default::default()
            },
            &|_| None,
            &mut |lo, _| lo,
        )
    };
    let out = run(&[], "on");
    let Some(Action::Lockdown { scope, clear_voice, .. }) = out.iter().find(|a| matches!(a, Action::Lockdown { .. }))
    else {
        panic!("{out:?}")
    };
    assert_eq!(scope, "all");
    assert!(clear_voice.is_empty());
    assert!(kinds(&out).contains("every text and voice channel"));
    run(&[], "off");
    let out = run(&[("what", "text")], "on");
    assert!(kinds(&out).contains("scope: \"text\""));
}

#[test]
fn anti_nuke_tells_staff_when_the_owner_account_goes_wild() {
    let (_tmp, bot) = bot();
    bot.settings.set(G, "moderation", "antiNuke", &serde_json::json!(true)).unwrap();
    bot.settings.set(G, "moderation", "logChannel", &serde_json::json!("800000000000000050")).unwrap();
    let mut out = Vec::new();
    for i in 0..3 {
        out = bot.on_destructive(G, OWNER, &[], "300000000000000001", NOW + i);
    }
    assert!(kinds(&out).contains("owner's account is deleting fast"), "{out:?}");
    assert!(!out.iter().any(|a| matches!(a, Action::Roles { .. } | Action::Ban { .. })));
}

#[test]
fn messages_are_kept_for_putting_back() {
    use gb_core::msgbackup;
    let (_tmp, bot) = bot();
    let kai = Member {
        id: "900000000000000001".into(),
        name: "Kai".into(),
        avatar: Some("https://cdn.example/a.png".into()),
        ..Default::default()
    };
    let ch = "800000000000000001";
    bot.settings.set(G, "moderation", "keepMessages", &serde_json::json!(3)).unwrap();
    for i in 0..5 {
        post(&bot, &kai, ch, &format!("10{i}"), &format!("hello {i}"), NOW + i);
    }
    let saved = bot.saved_messages(G, ch);
    assert_eq!(
        saved.iter().map(|m| m.content.as_str()).collect::<Vec<_>>(),
        ["hello 2", "hello 3", "hello 4"],
        "only the newest 3"
    );
    // one deleted by its author goes; a purge keeps them
    bot.on_messages_deleted(G, ch, &["104".into()]);
    assert_eq!(bot.saved_messages(G, ch).len(), 2);
    bot.on_messages_deleted(G, ch, &["102".into(), "103".into()]);
    assert_eq!(bot.saved_messages(G, ch).len(), 2);
    // during a lockdown nothing is pushed out, and the lockdown takes a snapshot
    let staff = Member { id: "900000000000000009".into(), perms: gb_core::perms::ADMINISTRATOR, ..Default::default() };
    let out = bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(ch),
            member: staff,
            name: "lockdown".into(),
            sub: Some("on".into()),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(out.iter().any(|a| matches!(a, Action::Snapshot { .. })), "{out:?}");
    for i in 5..9 {
        post(&bot, &kai, ch, &format!("10{i}"), &format!("hello {i}"), NOW + 100 + i);
    }
    assert_eq!(bot.saved_messages(G, ch).len(), 6);
    bot.on_messages_deleted(G, ch, &["105".into()]);
    assert_eq!(bot.saved_messages(G, ch).len(), 6, "kept while locked");
    // what a reposted message looks like
    let m = &bot.saved_messages(G, ch)[0];
    let (name, text) = Bot::repost_text(m);
    assert_eq!(name, "Kai");
    assert!(text.starts_with("hello 2") && text.contains("first sent <t:"), "{text}");
    assert_eq!(
        msgbackup::repost_name(&gb_data::backup::SavedMessage { name: "Discord Mod".into(), ..Default::default() }),
        "Disc0rd M0d"
    );
    // /backup messages in the channel puts them back
    bot.db.get().set_module_enabled(G, "backup", true).unwrap();
    let admin = Member { id: "900000000000000009".into(), perms: gb_core::perms::ADMINISTRATOR, ..Default::default() };
    let out = bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(ch),
            member: admin,
            name: "backup".into(),
            sub: Some("messages".into()),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    assert!(out.iter().any(|a| matches!(a, Action::Repost { .. })), "{out:?}");
}
