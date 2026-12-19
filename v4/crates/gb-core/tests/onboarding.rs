//! New members: the welcome DM, random welcome messages and the getting-started checklist.

use gb_core::{Action, Bot, FormEvent, Member, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const INTRO: &str = "800000000000000005";
const ROLE: &str = "950000000000000031";

#[test]
fn a_welcome_dm_with_a_checklist_that_ends_in_a_role() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    let kai = Member { id: "123456789012345678".into(), name: "Kai".into(), ..Default::default() };
    // nothing set: no DM
    assert!(!bot.on_member(G, &kai, true).iter().any(|a| matches!(a, Action::Dm { .. })));
    bot.settings.set(G, "member-management", "welcomeDm", &json!("Hi {username}, glad you're here!")).unwrap();
    bot.settings.set(G, "member-management", "introChannel", &json!(INTRO)).unwrap();
    bot.settings.set(G, "member-management", "checklistRole", &json!(ROLE)).unwrap();
    let out = bot.on_member(G, &kai, true);
    let dm = out
        .iter()
        .find_map(|a| match a {
            Action::Dm { card, .. } => Some(card.to_discord().unwrap().to_string()),
            _ => None,
        })
        .expect("a welcome DM");
    assert!(
        dm.contains("Hi Kai, glad you're here!")
            && dm.contains("Introduce yourself")
            && !dm.contains("Verify yourself"),
        "{dm}"
    );
    // the introduction finishes the only step this server uses
    let form = FormEvent {
        guild: G.into(),
        place: Place::channel(INTRO),
        member: kai.clone(),
        id: "intro:submit".into(),
        values: [("about".to_string(), "I like dogs".to_string())].into_iter().collect(),
        at_ms: 1,
        ..Default::default()
    };
    let done = bot.on_form(&form, &|_| None, &mut |lo, _| lo);
    assert!(done.iter().any(|a| matches!(a, Action::Roles { add, .. } if add == &vec![ROLE.to_string()])), "{done:?}");
    // once
    assert!(!bot.on_form(&form, &|_| None, &mut |lo, _| lo).iter().any(|a| matches!(a, Action::Roles { .. })));
}

#[test]
fn welcome_messages_are_picked_from_the_list() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.settings.set(G, "member-management", "welcomeEnabled", &json!(true)).unwrap();
    bot.settings.set(G, "member-management", "welcomeChannel", &json!("800000000000000001")).unwrap();
    bot.settings.set(G, "member-management", "welcomeMessage", &json!("Hello {username}")).unwrap();
    bot.settings
        .set(
            G,
            "member-management",
            "welcomeExtra",
            &json!(["Look who's here: {username}", "A wild {username} appeared"]),
        )
        .unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for n in 0..40 {
        let m = Member { id: format!("1234567890123456{n:02}"), name: "Kai".into(), ..Default::default() };
        for a in bot.on_member(G, &m, true) {
            if let Action::Send { card, .. } = a {
                let t = card.to_discord().unwrap().to_string();
                seen.insert(if t.contains("Hello Kai") {
                    0
                } else if t.contains("Look who") {
                    1
                } else if t.contains("A wild Kai") {
                    2
                } else {
                    9
                });
            }
        }
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![0, 1, 2]);
}
