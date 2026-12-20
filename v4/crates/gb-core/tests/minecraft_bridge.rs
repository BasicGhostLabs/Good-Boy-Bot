//! The Minecraft chat bridge: Discord to the game, and the game's log to Discord.

use gb_core::integrations::Fetch;
use gb_core::mcbridge::{parse_line, tellraw};
use gb_core::{Action, Bot, Member, MessageEvent, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";

#[test]
fn reads_the_log() {
    assert_eq!(
        parse_line("[12:34:56] [Server thread/INFO]: <Steve> hello there", true).as_deref(),
        Some("**Steve**: hello there")
    );
    assert_eq!(
        parse_line("[12:34:56 INFO]: [Not Secure] <Alex_2> gg @everyone", true).as_deref(),
        Some("**Alex\\_2**: gg @\u{200b}everyone")
    );
    assert_eq!(
        parse_line("[12:34:56] [Server thread/INFO]: Steve joined the game", true).as_deref(),
        Some("🟢 **Steve** joined")
    );
    assert_eq!(parse_line("[12:34:56] [Server thread/INFO]: Steve left the game", false), None);
    assert_eq!(
        parse_line("[12:34:56] [Server thread/INFO]: Steve has made the advancement [Stone Age]", true).as_deref(),
        Some("🏆 **Steve** got [Stone Age]")
    );
    assert_eq!(parse_line("[12:34:56] [Server thread/WARN]: <Steve> fake", true), None);
    assert_eq!(parse_line("[12:34:56] [Server thread/INFO]: Preparing spawn area: 83%", true), None);
    assert_eq!(parse_line("[12:34:56] [Server thread/INFO]: Done (3.2s)! For help, type \"help\"", true), None);
}

#[test]
fn both_ways() {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    bot.db.get().set_module_enabled(G, "integrations", true).unwrap();
    for (k, v) in [
        ("mcChatChannel", CH),
        ("mcRcon", "127.0.0.1:25575"),
        ("mcRconPassword", "pw"),
        ("mcLogFile", "/srv/mc/logs/latest.log"),
    ] {
        bot.settings.set(G, "integrations", k, &json!(v)).unwrap();
    }
    let kai = Member { id: "900000000000000001".into(), name: "Kai".into(), ..Default::default() };
    let say = |text: &str, channel: &str| {
        bot.on_message(
            &MessageEvent {
                guild: G.into(),
                place: Place::channel(channel),
                author: kai.clone(),
                id: "1".into(),
                text: text.into(),
                at_ms: 1,
                ..Default::default()
            },
            &mut |lo, _| lo,
        )
    };
    let out = say("hi from\ndiscord", CH);
    let Some(Action::Fetch(f)) = out.iter().find(|a| matches!(a, Action::Fetch(_))) else { panic!("{out:?}") };
    let Fetch::McSay { address, password, command } = &**f else { panic!() };
    assert_eq!((address.as_str(), password.as_str()), ("127.0.0.1:25575", "pw"));
    assert_eq!(command, &tellraw("Kai", "hi from discord"));
    assert!(command.starts_with("tellraw @a [") && command.contains("\"text\":\": hi from discord\""));
    assert!(!say("elsewhere", "800000000000000002").iter().any(|a| matches!(a, Action::Fetch(_))));

    assert_eq!(bot.mc_logs(), vec![(G.to_string(), "/srv/mc/logs/latest.log".to_string(), CH.to_string())]);
    let lines: Vec<String> = [
        "[1] [Server thread/INFO]: <Steve> a",
        "[1] [Server thread/INFO]: noise",
        "[1] [Server thread/INFO]: Alex joined the game",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let out = bot.on_mc_lines(G, &lines);
    assert_eq!(out.len(), 1);
    let Action::Send { channel, card, ping, .. } = &out[0] else { panic!() };
    assert_eq!(channel, CH);
    assert!(ping.is_empty());
    assert!(format!("{card:?}").contains("**Steve**: a\\n🟢 **Alex** joined"), "{card:?}");

    // passwords never leave the computer in a settings file, and are hidden in the history
    let file = String::from_utf8(gb_core::backup::settings_file(&bot.settings, G, 1)).unwrap();
    assert!(file.contains("mcRcon") && !file.contains("mcRconPassword"));
}
