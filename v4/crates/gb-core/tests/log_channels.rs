//! Each kind of log can go to its own channel (`/logs send`), and a warning's log keeps an exact copy of what the
//! member was told.
use gb_core::perms::{ADMINISTRATOR, MODERATE_MEMBERS};
use gb_core::{Action, Bot, CommandEvent, Member, Place};
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const MOD_LOG: &str = "800000000000000010";
const SERVER_LOG: &str = "800000000000000011";
const WARNS: &str = "800000000000000012";
const VOICE: &str = "800000000000000013";
const NOW: i64 = 1_800_000_000_000;

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(gb_data::Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    (tmp, bot)
}
fn member(id: &str, name: &str, perms: u64) -> Member {
    Member { id: id.into(), name: name.into(), perms, ..Default::default() }
}
fn cmd(who: &Member, name: &str, sub: Option<&str>, target: Option<&Member>, args: &[(&str, &str)]) -> CommandEvent {
    CommandEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: who.clone(),
        name: name.into(),
        sub: sub.map(str::to_string),
        target: target.cloned(),
        args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        at_ms: NOW,
        from_form: true,
        ..Default::default()
    }
}
fn run(bot: &Bot, ev: CommandEvent) -> Vec<Action> {
    bot.on_command(&ev, &|_| None, &mut |lo, _| lo)
}
fn sent_to(out: &[Action]) -> Vec<(String, String)> {
    out.iter()
        .filter_map(|a| match a {
            Action::Send { channel, card, .. } => {
                Some((channel.clone(), card.to_discord().unwrap().to_string().replace("\\n", "\n")))
            }
            _ => None,
        })
        .collect()
}
fn reply(out: &[Action]) -> String {
    match &out[0] {
        Action::Reply { card } => card.to_discord().unwrap().to_string().replace("\\n", "\n"),
        a => panic!("{a:?}"),
    }
}

#[test]
fn every_log_can_have_its_own_channel() {
    let (_t, bot) = bot();
    let (admin, modr, kai) = (
        member("900000000000000009", "Ada", ADMINISTRATOR),
        member("900000000000000005", "Mo", MODERATE_MEMBERS),
        member("900000000000000001", "Kai", 0),
    );
    run(
        &bot,
        cmd(
            &admin,
            "logs",
            Some("setup"),
            None,
            &[("mod_channel", MOD_LOG), ("server_channel", SERVER_LOG), ("voice", "true")],
        ),
    );

    // nothing of their own yet: warnings go to the mod log, voice to the server log
    let out = run(&bot, cmd(&modr, "warn", None, Some(&kai), &[("reason", "Spamming")]));
    assert_eq!(sent_to(&out)[0].0, MOD_LOG);
    let out = bot.on_voice(G, &kai, Some("800000000000000500"), false);
    assert_eq!(sent_to(&out).first().map(|s| s.0.as_str()), Some(SERVER_LOG));

    // each one sent to its own channel
    let said = reply(&run(&bot, cmd(&admin, "logs", Some("send"), None, &[("log", "warns"), ("channel", WARNS)])));
    assert!(
        said.contains(&format!("**Warnings** now go to <#{WARNS}>")) && said.contains("Where each log goes"),
        "{said}"
    );
    run(&bot, cmd(&admin, "logs", Some("send"), None, &[("log", "voice"), ("channel", VOICE)]));
    let out = run(&bot, cmd(&modr, "warn", None, Some(&kai), &[("reason", "Again")]));
    assert_eq!(sent_to(&out).iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), [WARNS]);
    let out = bot.on_voice(G, &kai, None, false);
    assert_eq!(sent_to(&out).first().map(|s| s.0.as_str()), Some(VOICE));
    // a timeout still goes to the mod log
    let out = run(&bot, cmd(&modr, "timeout", None, Some(&kai), &[("duration", "10m"), ("reason", "Calm down")]));
    assert!(sent_to(&out).iter().any(|s| s.0 == MOD_LOG));

    // and back again
    let said = reply(&run(&bot, cmd(&admin, "logs", Some("send"), None, &[("log", "warns")])));
    assert!(said.contains("go back to the mod log"), "{said}");
    let out = run(&bot, cmd(&modr, "warn", None, Some(&kai), &[("reason", "Third")]));
    assert_eq!(sent_to(&out)[0].0, MOD_LOG);
    // the dashboard can set them too
    assert!(gb_core::moderation::SETTINGS.iter().any(|d| d.key == "logToVoice"));
    assert_eq!(gb_core::settings::group("moderation", "logToWarns"), "Where each log goes");
}

#[test]
fn a_warning_log_keeps_an_exact_copy_of_what_the_member_was_told() {
    let (_t, bot) = bot();
    let (modr, kai) = (member("900000000000000005", "Mo", MODERATE_MEMBERS), member("900000000000000001", "Kai", 0));
    bot.settings.set(G, "moderation", "logChannel", &json!(MOD_LOG)).unwrap();
    bot.settings.set(G, "moderation", "logToWarns", &json!(WARNS)).unwrap();
    let out = run(&bot, cmd(&modr, "warn", None, Some(&kai), &[("reason", "Please stop posting links")]));
    let dm = out
        .iter()
        .find_map(|a| match a {
            Action::Dm { card, .. } => Some(card.to_discord().unwrap().to_string()),
            _ => None,
        })
        .unwrap();
    assert!(dm.contains("**Ghost Town**: you were warned: Please stop posting links"));
    let (channel, log) = &sent_to(&out)[0];
    assert_eq!(channel, WARNS);
    assert!(
        log.contains("Exact message sent to them (DM)")
            && log.contains("> **Ghost Town**: you were warned: Please stop posting links"),
        "{log}"
    );
    // kept on the case, so the app and the history can show it later
    let saved = bot.db.get().data_get(G, "moderation", &format!("hist:{}", kai.id)).unwrap().unwrap();
    assert_eq!(saved[0]["told"], "**Ghost Town**: you were warned: Please stop posting links");
    assert_eq!(saved[0]["dm"], true);
    assert_eq!(saved[0]["severity"], "medium", "the rest of the case is kept");

    // with DMs off, the log says nothing was sent, and what they would have been told
    bot.settings.set(G, "moderation", "dmOnAction", &json!(false)).unwrap();
    let out = run(&bot, cmd(&modr, "warn", None, Some(&kai), &[("reason", "Second time")]));
    assert!(!out.iter().any(|a| matches!(a, Action::Dm { .. })));
    assert!(sent_to(&out)[0].1.contains("**Not sent** (DMs to members are off)"));
}

#[test]
fn messages_good_boy_or_other_bots_tidy_away_are_not_logged_as_deleted() {
    let (_t, bot) = bot();
    bot.directory.set_me("900000000000000777");
    bot.settings.set(G, "moderation", "logChannel", &json!(MOD_LOG)).unwrap();
    let said = |id: &str, who: Member, text: &str| {
        let ev = gb_core::MessageEvent {
            guild: G.into(),
            place: Place::channel(CH),
            author: who,
            id: id.into(),
            text: text.into(),
            at_ms: NOW,
            ..Default::default()
        };
        bot.on_message(&ev, &mut |lo, _| lo);
    };
    let person = member("900000000000000001", "Kai", 0);
    let good_boy = Member { bot: true, ..member("900000000000000777", "Good Boy", 0) };
    let other_bot = Member { bot: true, ..member("900000000000000888", "Sticky Bot", 0) };
    said("1000000000000000001", person, "hello");
    said("1000000000000000002", good_boy.clone(), "📌 Read the rules!");
    said("1000000000000000003", other_bot, "📌 Old sticky");
    said("1000000000000000004", good_boy, "Server news from staff");
    let del =
        |ids: &[&str]| sent_to(&bot.on_messages_deleted(G, CH, &ids.iter().map(|s| s.to_string()).collect::<Vec<_>>()));
    // a person's message deleted: logged
    assert!(del(&["1000000000000000001"])[0].1.contains("hello"));
    // Good Boy moving its own sticky message: not logged
    bot.deleting("1000000000000000002");
    assert!(del(&["1000000000000000002"]).is_empty());
    // another bot tidying up: not logged
    assert!(del(&["1000000000000000003"]).is_empty());
    // a Good Boy message someone else deleted: logged, with what it said
    assert!(del(&["1000000000000000004"])[0].1.contains("Server news from staff"));
    // a purge's messages are in the purge log, not one by one
    for id in ["1000000000000000005", "1000000000000000006"] {
        bot.deleting(id);
    }
    assert!(del(&["1000000000000000005", "1000000000000000006"]).is_empty());
}
