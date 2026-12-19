//! Tickets and modmail: saved replies, replies sent as Staff, no-answer pings.

use gb_core::perms::ADMINISTRATOR;
use gb_core::{Action, Bot, ButtonEvent, FormEvent, Member, MessageEvent, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const TICKET: &str = "810000000000000001";
const NOW: i64 = 1_800_000_000_000;
const ROLE: &str = "950000000000000009";

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.settings.set(G, "support", "staffRole", &json!(ROLE)).unwrap();
    bot.db.get().data_set(G, "support", &format!("ticket:{TICKET}"), &json!({ "number": 1, "opener": "123456789012345678", "status": "open", "type": "other", "typeLabel": "Other", "createdAt": NOW, "lastActivity": NOW, "waitingSince": NOW })).unwrap();
    (tmp, bot)
}
fn text(a: &Action) -> String {
    let (Action::Reply { card } | Action::Update { card } | Action::Send { card, .. } | Action::Dm { card, .. }) = a
    else {
        panic!("not a card: {a:?}")
    };
    card.to_discord().unwrap().to_string().replace("\\n", "\n")
}
fn press(bot: &Bot, who: &Member, id: &str, values: &[&str]) -> Vec<Action> {
    bot.on_button(
        &ButtonEvent {
            guild: G.into(),
            place: Place::channel(TICKET),
            member: who.clone(),
            id: id.into(),
            values: values.iter().map(|v| v.to_string()).collect(),
            at_ms: NOW + 1000,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn staff() -> Member {
    Member { id: "900000000000000001".into(), name: "Ari".into(), perms: ADMINISTRATOR, ..Default::default() }
}
fn ticket(bot: &Bot) -> serde_json::Value {
    bot.db.get().data_get(G, "support", &format!("ticket:{TICKET}")).unwrap().unwrap()
}

#[test]
fn saved_replies_are_sent_as_staff() {
    let (_t, bot) = bot();
    bot.settings
        .set(G, "support", "savedReplies", &json!(["Thanks | Thanks {user}, we're looking into it.", "broken line"]))
        .unwrap();
    let member = Member { id: "123456789012345678".into(), name: "Kai".into(), ..Default::default() };
    assert!(text(&press(&bot, &member, "ticket:sreply", &[])[0]).contains("Only staff"));
    let menu = text(&press(&bot, &staff(), "ticket:sreply", &[])[0]);
    assert!(menu.contains("Thanks") && menu.contains("__write") && !menu.contains("broken"), "{menu}");
    let sent = press(&bot, &staff(), "ticket:sreplypick", &["Thanks"]);
    let posted = text(&sent[1]);
    assert!(
        posted.contains("💬 Staff")
            && posted.contains("Thanks <@123456789012345678>, we're looking into it.")
            && !posted.contains("Ari"),
        "{posted}"
    );
    let t = ticket(&bot);
    assert!(t["waitingSince"].is_null() && t["firstResponseAt"].is_i64());
    // writing your own opens a popup; with names shown, it is signed
    assert!(
        matches!(&press(&bot, &staff(), "ticket:sreplypick", &["__write"])[0], Action::Form { id, .. } if id == "ticket:sreplyform")
    );
    bot.settings.set(G, "support", "replyShowsName", &json!(true)).unwrap();
    let form = FormEvent {
        guild: G.into(),
        place: Place::channel(TICKET),
        member: staff(),
        id: "ticket:sreplyform".into(),
        values: [("text".to_string(), "On it!".to_string())].into_iter().collect(),
        at_ms: NOW,
        ..Default::default()
    };
    let out = bot.on_form(&form, &|_| None, &mut |lo, _| lo);
    assert!(text(&out[1]).contains("💬 Ari") && text(&out[1]).contains("On it!"));
}

#[test]
fn staff_are_pinged_when_a_member_waits_too_long() {
    let (_t, bot) = bot();
    // off by default
    assert!(!bot
        .on_tick(NOW + 3_600_000, &mut |lo, _| lo)
        .iter()
        .any(|(_, a)| matches!(a, Action::Send { channel, .. } if channel == TICKET)));
    bot.settings.set(G, "support", "staffPingMinutes", &json!(30)).unwrap();
    assert!(!bot
        .on_tick(NOW + 10 * 60_000, &mut |lo, _| lo)
        .iter()
        .any(|(_, a)| matches!(a, Action::Send { channel, .. } if channel == TICKET)));
    let pings: Vec<_> = bot
        .on_tick(NOW + 45 * 60_000, &mut |lo, _| lo)
        .into_iter()
        .filter(|(_, a)| matches!(a, Action::Send { channel, .. } if channel == TICKET))
        .collect();
    assert_eq!(pings.len(), 1);
    assert!(matches!(&pings[0].1, Action::Send { roles, .. } if roles == &vec![ROLE.to_string()]));
    assert!(text(&pings[0].1).contains("waiting 45 minutes"));
    // only once
    assert!(!bot
        .on_tick(NOW + 50 * 60_000, &mut |lo, _| lo)
        .iter()
        .any(|(_, a)| matches!(a, Action::Send { channel, .. } if channel == TICKET)));
    // a staff message ends the wait; the member's next message starts a new one
    let says = |who: Member, at: i64| MessageEvent {
        guild: G.into(),
        place: Place::channel(TICKET),
        author: who,
        id: format!("{at}"),
        text: "hi".into(),
        mentions: 0,
        mentioned: Vec::new(),
        files: Vec::new(),
        at_ms: at,
    };
    bot.on_message(&says(Member { roles: vec![ROLE.into()], ..staff() }, NOW + 51 * 60_000), &mut |lo, _| lo);
    assert!(ticket(&bot)["waitingSince"].is_null());
    bot.on_message(
        &says(Member { id: "123456789012345678".into(), name: "Kai".into(), ..Default::default() }, NOW + 52 * 60_000),
        &mut |lo, _| lo,
    );
    assert_eq!(ticket(&bot)["waitingSince"], NOW + 52 * 60_000);
}
