//! Pictures are uploaded, not pasted as links: the plural system's members, polls, `/say` and custom commands.
//! An upload's own link stops working after a while, so the ones that are kept are sent somewhere lasting first.
//! Also the plural system's "Switch who's talking" popup, which holds for the whole server.

use gb_core::perms::ADMINISTRATOR;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, FieldKind, FormEvent, Member, MessageEvent, Place};
use gb_data::Store;
use std::collections::BTreeMap;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const OTHER: &str = "800000000000000002";
const NOW: i64 = 1_800_000_000_000;
const UPLOAD: &str = "https://cdn.discordapp.com/ephemeral-attachments/1/2/kai.png?ex=6000&is=5000&hm=ab";
const LASTING: &str = "https://cdn.discordapp.com/attachments/3/4/picture.png?ex=6001&is=5001&hm=cd";

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    for m in ["plural", "engagement", "messages", "tags"] {
        bot.db.get().set_module_enabled(G, m, true).unwrap();
    }
    (tmp, bot)
}
fn member(id: &str, name: &str, perms: u64) -> Member {
    Member { id: id.into(), name: name.into(), perms, ..Default::default() }
}
fn command(bot: &Bot, who: &Member, name: &str, sub: Option<&str>, args: &[(&str, &str)]) -> Vec<Action> {
    let args: BTreeMap<String, String> = args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            name: name.into(),
            sub: sub.map(str::to_string),
            args,
            at_ms: NOW,
            from_form: true,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn form(bot: &Bot, who: &Member, id: &str, values: &[(&str, &str)], files: &[(&str, &str)]) -> Vec<Action> {
    bot.on_form(
        &FormEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            id: id.into(),
            values: values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            files: files
                .iter()
                .map(|(k, link)| (k.to_string(), vec![("kai.png".to_string(), link.to_string(), 1000)]))
                .collect(),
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
            place: Place::channel(CH),
            member: who.clone(),
            id: id.into(),
            message: "1".into(),
            values: Vec::new(),
            at_ms: NOW,
        },
        &|_| None,
        &mut |lo, _| lo,
    )
}
fn says(bot: &Bot, who: &Member, channel: &str, text: &str, at: i64) -> Vec<Action> {
    bot.on_message(
        &MessageEvent {
            guild: G.into(),
            place: Place::channel(channel),
            author: who.clone(),
            id: format!("m{at}"),
            text: text.into(),
            at_ms: at,
            ..Default::default()
        },
        &mut |lo, _| lo,
    )
}
fn proxied(out: &[Action]) -> Option<(String, Option<String>)> {
    out.iter().find_map(|a| match a {
        Action::Proxy { name, avatar, .. } => Some((name.clone(), avatar.clone())),
        _ => None,
    })
}
fn hosted(out: &[Action]) -> Option<(String, String, String)> {
    out.iter().find_map(|a| match a {
        Action::HostPicture { user, url, note, .. } => Some((user.clone(), url.clone(), note.clone())),
        _ => None,
    })
}
fn said(out: &[Action]) -> String {
    out.iter()
        .filter_map(|a| match a {
            Action::Reply { card } | Action::Update { card } | Action::Send { card, .. } => Some(card.lines.join(" ")),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

#[test]
fn a_plural_members_picture_is_uploaded_and_kept() {
    let (_t, bot) = bot();
    let kai = member("900000000000000011", "Kai", 0);
    let out = command(&bot, &kai, "plural", Some("add"), &[("member", "Luna"), ("prefix", "l:"), ("picture", UPLOAD)]);
    assert!(said(&out).contains("Added **Luna**"), "{}", said(&out));
    let (user, url, note) = hosted(&out).expect("the upload is sent somewhere lasting");
    assert_eq!((user.as_str(), url.as_str()), (kai.id.as_str(), UPLOAD));
    // until it is kept, the upload itself is used
    let (_, avatar) = proxied(&says(&bot, &kai, CH, "l: hi", NOW + 1)).unwrap();
    assert_eq!(avatar.as_deref(), Some(UPLOAD));
    assert!(bot.on_picture(G, &note, Ok(LASTING.into()), NOW).is_empty());
    let (name, avatar) = proxied(&says(&bot, &kai, CH, "l: hello", NOW + 2)).unwrap();
    assert_eq!((name.as_str(), avatar.as_deref()), ("Luna", Some(LASTING)));
    // a typed link still works and is not sent anywhere
    let out =
        command(&bot, &kai, "plural", Some("edit"), &[("member", "Luna"), ("avatar", "https://example.com/luna.png")]);
    assert!(hosted(&out).is_none());
    let (_, avatar) = proxied(&says(&bot, &kai, CH, "l: again", NOW + 3)).unwrap();
    assert_eq!(avatar.as_deref(), Some("https://example.com/luna.png"));
    // an upload in /plural edit wins over the link box and is kept
    let out = command(&bot, &kai, "plural", Some("edit"), &[("member", "Luna"), ("picture", UPLOAD), ("avatar", "-")]);
    assert!(hosted(&out).is_some());
    // closed private messages: the member is told the picture may stop showing
    let (_, _, note) = hosted(&out).unwrap();
    let told = bot.on_picture(G, &note, Err("I couldn't send you a private message.".into()), NOW);
    assert!(
        matches!(&told[..], [Action::Dm { card, .. }] if card.lines.join(" ").contains("/plural edit")),
        "{told:?}"
    );
    // a plain word is refused
    let out = command(&bot, &kai, "plural", Some("add"), &[("member", "Sol"), ("avatar", "my picture")]);
    assert!(said(&out).contains("uploaded or be an https link"), "{}", said(&out));
}

#[test]
fn the_plural_popup_makes_the_picture_an_upload_box() {
    let fields = gb_core::forms::fields_for(
        gb_core::bot::commands()
            .find(|c| c.name == "plural")
            .unwrap()
            .subs
            .iter()
            .find(|s| s.name == "add")
            .unwrap()
            .options,
    );
    let pic = fields.iter().find(|f| f.id == "picture").expect("a picture box");
    assert_eq!(pic.kind, FieldKind::Files { most: 1 });
}

#[test]
fn an_upload_in_a_command_popup_reaches_the_command() {
    let (_t, bot) = bot();
    let kai = member("900000000000000011", "Kai", 0);
    // /plural add with nothing filled in opens its popup (part 1 of 2: six boxes, five to a popup)
    let opened = bot.on_command(
        &CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: kai.clone(),
            name: "plural".into(),
            sub: Some("add".into()),
            at_ms: NOW,
            ..Default::default()
        },
        &|_| None,
        &mut |lo, _| lo,
    );
    let Some(Action::Form { id, fields, .. }) = opened.first() else { panic!("{opened:?}") };
    assert!(fields.iter().any(|f| f.id == "picture" && matches!(f.kind, FieldKind::Files { .. })), "{fields:?}");
    let out = form(&bot, &kai, id, &[("member", "Luna")], &[("picture", UPLOAD)]);
    // part 1 saved: continue to part 2
    let next = out
        .iter()
        .find_map(|a| match a {
            Action::Reply { card } => card.buttons.first().map(|b| b.id.clone()),
            _ => None,
        })
        .expect("a Continue button");
    let reopened = press(&bot, &kai, &next);
    let Some(Action::Form { id, .. }) = reopened.first() else { panic!("{reopened:?}") };
    let done = form(&bot, &kai, id, &[("pronouns", "she/her")], &[]);
    assert!(said(&done).contains("Added **Luna**"), "{}", said(&done));
    assert_eq!(hosted(&done).map(|h| h.1).as_deref(), Some(UPLOAD));
}

#[test]
fn who_is_talking_is_picked_in_a_popup_and_holds_across_the_server() {
    let (_t, bot) = bot();
    let kai = member("900000000000000011", "Kai", 0);
    command(&bot, &kai, "plural", Some("add"), &[("member", "Luna"), ("prefix", "l:")]);
    command(&bot, &kai, "plural", Some("add"), &[("member", "Sol"), ("prefix", "s:")]);
    let out = command(&bot, &kai, "plural", Some("switch"), &[]);
    let Some(Action::Form { id, fields, title }) = out.first() else { panic!("{out:?}") };
    assert_eq!(id, "plu:switch");
    assert!(title.chars().count() <= 45);
    let FieldKind::Select(choices) = &fields[0].kind else { panic!("{fields:?}") };
    let values: Vec<&str> = choices.iter().map(|c| c.1.as_str()).collect();
    assert_eq!(values, ["~off", "~latch", "=Luna", "=Sol"]);
    assert_eq!(fields[0].value.as_deref(), Some("~off"), "it starts on who is talking now");
    // the list has the same popup on a button
    let list = command(&bot, &kai, "plural", Some("list"), &[]);
    assert!(matches!(&list[..], [Action::Reply { card }] if card.buttons.iter().any(|b| b.id == "plu:switch")));
    assert!(matches!(press(&bot, &kai, "plu:switch").first(), Some(Action::Form { .. })));
    let picked = form(&bot, &kai, "plu:switch", &[("who", "=Sol")], &[]);
    assert!(said(&picked).contains("**Sol** is talking"), "{}", said(&picked));
    // no tags needed, in any channel of the server
    assert_eq!(proxied(&says(&bot, &kai, CH, "hello", NOW + 1)).unwrap().0, "Sol");
    assert_eq!(proxied(&says(&bot, &kai, OTHER, "over here too", NOW + 2)).unwrap().0, "Sol");
    // tags still pick someone else for one message
    assert_eq!(proxied(&says(&bot, &kai, CH, "l: just me, Luna", NOW + 3)).unwrap().0, "Luna");
    assert_eq!(proxied(&says(&bot, &kai, CH, "back to Sol", NOW + 4)).unwrap().0, "Sol");
    // the popup opens on the current pick
    let again = press(&bot, &kai, "plu:switch");
    let Some(Action::Form { fields, .. }) = again.first() else { panic!() };
    assert_eq!(fields[0].value.as_deref(), Some("=Sol"));
    form(&bot, &kai, "plu:switch", &[("who", "~off")], &[]);
    assert!(proxied(&says(&bot, &kai, CH, "just me", NOW + 5)).is_none());
    form(&bot, &kai, "plu:switch", &[("who", "~latch")], &[]);
    says(&bot, &kai, CH, "s: me again", NOW + 6);
    assert_eq!(proxied(&says(&bot, &kai, CH, "still Sol", NOW + 7)).unwrap().0, "Sol");
    // someone else's system is their own
    let ana = member("900000000000000012", "Ana", 0);
    assert!(proxied(&says(&bot, &ana, CH, "hi", NOW + 8)).is_none());
    assert!(said(&form(&bot, &ana, "plu:switch", &[("who", "=Sol")], &[])).contains("no members"));
}

#[test]
fn a_big_system_can_type_a_name_in_the_popup() {
    let (_t, bot) = bot();
    let kai = member("900000000000000011", "Kai", 0);
    for n in 0..30 {
        command(&bot, &kai, "plural", Some("add"), &[("member", &format!("Member {n}"))]);
    }
    let out = command(&bot, &kai, "plural", Some("switch"), &[]);
    let Some(Action::Form { fields, .. }) = out.first() else { panic!("{out:?}") };
    let FieldKind::Select(choices) = &fields[0].kind else { panic!() };
    assert!(choices.len() <= 25, "Discord lists up to 25");
    assert!(!fields[0].required);
    assert!(fields.iter().any(|f| f.id == "name"), "a box to type someone not in the list");
    let picked = form(&bot, &kai, "plu:switch", &[("name", "member 29")], &[]);
    assert!(said(&picked).contains("**Member 29** is talking"), "{}", said(&picked));
    assert!(said(&form(&bot, &kai, "plu:switch", &[("name", "Nobody")], &[])).contains("don't have a member"));
}

#[test]
fn a_poll_picture_is_uploaded_and_the_poll_waits_for_it_to_be_kept() {
    let (_t, bot) = bot();
    let boss = member("900000000000000013", "Boss", ADMINISTRATOR);
    let out = command(
        &bot,
        &boss,
        "poll",
        Some("create"),
        &[("question", "Pizza?"), ("option1", "Yes"), ("option2", "No"), ("picture", UPLOAD)],
    );
    assert!(said(&out).contains("Poll started"), "{out:?}");
    assert!(!out.iter().any(|a| matches!(a, Action::Post { .. })), "the poll waits for its picture");
    let (_, url, note) = hosted(&out).expect("kept first");
    assert_eq!(url, UPLOAD);
    let posted = bot.on_picture(G, &note, Ok(LASTING.into()), NOW);
    match &posted[..] {
        [Action::Post { channel, card, note, .. }] => {
            assert_eq!(channel, CH);
            assert_eq!(card.images, [LASTING]);
            assert!(note.starts_with("poll:"));
        }
        other => panic!("{other:?}"),
    }
    // if it could not be kept, the poll still goes up with the upload (Discord keeps it with the message)
    let out = command(
        &bot,
        &boss,
        "poll",
        Some("create"),
        &[("question", "Tacos?"), ("option1", "Yes"), ("option2", "No"), ("picture", UPLOAD)],
    );
    let (_, _, note) = hosted(&out).unwrap();
    let posted = bot.on_picture(G, &note, Err("closed".into()), NOW);
    assert!(matches!(&posted[..], [Action::Post { card, .. }] if card.images == [UPLOAD]));
    // a link is used as it is
    let out = command(
        &bot,
        &boss,
        "poll",
        Some("create"),
        &[("question", "Soup?"), ("option1", "Yes"), ("option2", "No"), ("picture_link", "https://example.com/s.png")],
    );
    assert!(hosted(&out).is_none());
    assert!(out.iter().any(|a| matches!(a, Action::Post { card, .. } if card.images == ["https://example.com/s.png"])));
}

#[test]
fn the_poll_popup_takes_an_upload_and_asks_yes_or_no_from_a_list() {
    let (_t, bot) = bot();
    let boss = member("900000000000000013", "Boss", ADMINISTRATOR);
    let out = command(&bot, &boss, "poll", Some("create"), &[]);
    let Some(Action::Form { id, fields, .. }) = out.first() else { panic!("{out:?}") };
    assert!(fields.len() <= 5);
    assert!(fields.iter().any(|f| f.id == "multiple" && matches!(f.kind, FieldKind::Select(_))));
    assert!(fields.iter().any(|f| f.id == "picture" && matches!(f.kind, FieldKind::Files { most: 1 })));
    let out = form(
        &bot,
        &boss,
        id,
        &[("question", "Pizza?"), ("options", "Yes\nNo"), ("multiple", "yes")],
        &[("picture", UPLOAD)],
    );
    assert!(hosted(&out).is_some(), "{out:?}");
}

#[test]
fn say_takes_an_upload_and_the_builder_has_an_add_a_picture_popup() {
    let (_t, bot) = bot();
    let boss = member("900000000000000013", "Boss", ADMINISTRATOR);
    let out = command(&bot, &boss, "say", Some("send"), &[("message", "Hello"), ("image", UPLOAD)]);
    assert!(
        out.iter().any(|a| matches!(a, Action::Send { card, .. } if card.images == [UPLOAD])),
        "the upload goes up with the message (the Discord layer sends it as the message's own file): {out:?}"
    );
    let out =
        command(&bot, &boss, "say", Some("send"), &[("message", "Hello"), ("image_link", "https://example.com/a.png")]);
    assert!(out.iter().any(|a| matches!(a, Action::Send { card, .. } if card.images == ["https://example.com/a.png"])));
    // the builder: write it, then add a picture from its own popup
    let shown = form(&bot, &boss, "say:build", &[("text", "News"), ("channel", CH)], &[]);
    let Some(Action::Reply { card }) = shown.first() else { panic!("{shown:?}") };
    assert!(card.buttons.iter().any(|b| b.id == "say:pic"), "{card:?}");
    let popup = press(&bot, &boss, "say:pic");
    let Some(Action::Form { id, fields, .. }) = popup.first() else { panic!("{popup:?}") };
    assert_eq!(id, "say:pic");
    assert!(matches!(fields[0].kind, FieldKind::Files { most: 1 }));
    let shown = form(&bot, &boss, "say:pic", &[], &[("upload", UPLOAD)]);
    let Some(Action::Reply { card }) = shown.first() else { panic!("{shown:?}") };
    assert_eq!(card.images, [UPLOAD]);
    // changing the words keeps the uploaded picture (its box only shows typed links)
    let edit = press(&bot, &boss, "say:edit");
    let Some(Action::Form { fields, .. }) = edit.first() else { panic!() };
    assert!(fields.iter().all(|f| !f.value.as_deref().unwrap_or("").contains("ephemeral")));
    let shown = form(&bot, &boss, "say:build", &[("text", "News, changed"), ("channel", CH)], &[]);
    let Some(Action::Reply { card }) = shown.first() else { panic!() };
    assert_eq!(card.images, [UPLOAD]);
    let posted = press(&bot, &boss, "say:post");
    assert!(posted.iter().any(|a| matches!(a, Action::Send { card, .. } if card.images == [UPLOAD])), "{posted:?}");
    // a wrong link in the picture popup is refused
    assert!(said(&form(&bot, &boss, "say:pic", &[("link", "picture please")], &[])).contains("https://"));
}

#[test]
fn a_custom_command_picture_is_uploaded_and_kept() {
    let (_t, bot) = bot();
    let boss = member("900000000000000013", "Boss", ADMINISTRATOR);
    let out =
        command(&bot, &boss, "tags", Some("add"), &[("name", "rules"), ("response", "Be nice"), ("image", UPLOAD)]);
    assert!(said(&out).contains("rules"), "{out:?}");
    let (user, url, _) = hosted(&out).expect("kept");
    assert_eq!((user.as_str(), url.as_str()), (boss.id.as_str(), UPLOAD));
}
