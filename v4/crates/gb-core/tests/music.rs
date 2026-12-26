//! Music: the queue, what the voice layer is asked to do, what happens when it reports back, and reading what
//! yt-dlp says about a link.

use gb_core::music::{safe_art, tracks_from_ytdlp, Heard, MusicCmd};
use gb_core::{Action, Bot, CommandEvent, Member, Place};
use gb_data::Store;
use serde_json::json;

const G: &str = "700000000000000001";
const CH: &str = "800000000000000001";
const VC: &str = "800000000000000099";
const NOW: i64 = 1_800_000_000_000;

fn bot() -> (tempfile::TempDir, Bot) {
    let tmp = tempfile::tempdir().unwrap();
    let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
    bot.on_server(G, "Ghost Town");
    (tmp, bot)
}
fn member(id: &str) -> Member {
    Member { id: id.into(), name: format!("m{id}"), ..Default::default() }
}
fn play(bot: &Bot, who: &Member, song: &str, at: i64) -> Vec<Action> {
    let ev = CommandEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: who.clone(),
        name: "music".into(),
        sub: Some("play".into()),
        args: [("song".to_string(), song.to_string())].into(),
        at_ms: at,
        from_form: true,
        ..Default::default()
    };
    bot.on_command(&ev, &|_| None, &mut |lo, _| lo)
}
fn said(a: &Action) -> String {
    let (Action::Reply { card } | Action::FollowUp { card } | Action::Send { card, .. } | Action::Flash { card, .. }) =
        a
    else {
        panic!("not a card: {a:?}")
    };
    card.to_discord().unwrap().to_string()
}
fn played(actions: &[Action]) -> Option<(String, String)> {
    actions.iter().find_map(|a| match a {
        Action::Music { cmd: MusicCmd::Play { voice, track, .. }, .. } => Some((voice.clone(), track.title.clone())),
        _ => None,
    })
}
fn uid_playing(bot: &Bot) -> String {
    bot.players.with(G, |p| p.now.as_ref().map(|t| t.uid.clone())).unwrap()
}

#[test]
fn songs_play_in_order_and_the_player_starts_over_when_disconnected() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    // not in voice: told to join first
    assert!(said(&play(&bot, &kai, "https://example.com/a.mp3", NOW)[0]).contains("Join a voice channel first"));
    // the bot learns where people are from Discord's voice events
    bot.on_voice(G, &kai, Some(VC), true);
    assert_eq!(bot.directory.voice_of(G, "1").as_deref(), Some(VC));

    // a link straight to an audio file plays at once, in Kai's channel
    let out = play(&bot, &kai, "https://example.com/music/Morning%20Song.mp3", NOW);
    assert!(said(&out[0]).contains("Playing"), "{out:?}");
    assert_eq!(played(&out), Some((VC.to_string(), "Morning Song".to_string())));
    // a second song waits its turn
    let out = play(&bot, &kai, "https://example.com/b.ogg", NOW + 1000);
    assert!(said(&out[0]).contains("#1 in the queue"), "{out:?}");
    assert!(played(&out).is_none());

    // the voice layer says the first one ended: the next one is asked for
    let first = uid_playing(&bot);
    let out = bot.on_music(G, 0, Heard::Ended(first.clone()), NOW + 60_000);
    assert_eq!(played(&out).map(|p| p.1), Some("b".to_string()));
    // news about a song that is no longer playing (a skipped one ending late) changes nothing
    assert!(played(&bot.on_music(G, 0, Heard::Ended(first), NOW + 61_000)).is_none());

    // someone disconnects the bot: nothing is playing, the queue is empty, and it is not still "in" the channel
    play(&bot, &kai, "https://example.com/c.ogg", NOW + 62_000);
    bot.on_music(G, 0, Heard::Left, NOW + 63_000);
    bot.players.with(G, |p| {
        assert!(p.now.is_none() && p.queue.is_empty() && p.voice.is_none());
        assert_eq!(p.history.last().map(|t| t.title.as_str()), Some("b"));
    });
    // and music starts again normally afterwards
    assert!(played(&play(&bot, &kai, "https://example.com/d.mp3", NOW + 64_000)).is_some());
}

#[test]
fn sites_and_searches_wait_for_the_bot_owner() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    // media links are off until the bot's owner turns them on, so nothing is looked up
    let out = play(&bot, &kai, "https://www.youtube.com/watch?v=abc", NOW);
    assert!(said(&out[0]).contains("Media links"), "{out:?}");
    assert!(!out.iter().any(|a| matches!(a, Action::Music { .. })));
    // a radio station from the server's list always works
    bot.settings.set(G, "music", "stations", &json!(["Lofi Ghost | https://radio.example.com/live"])).unwrap();
    assert_eq!(played(&play(&bot, &kai, "lofi ghost", NOW)).map(|p| p.1), Some("Lofi Ghost".to_string()));

    // the owner turns media links on: a search is handed to the voice layer to look up
    bot.directory.set_bot_owner(Some("42".into()));
    let owner = member("42");
    let ev = gb_core::ButtonEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: owner,
        id: "mu:mediaon".into(),
        at_ms: NOW,
        ..Default::default()
    };
    let out = bot.on_button(&ev, &|_| None, &mut |lo, _| lo);
    assert!(out.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::GetTools, .. })), "{out:?}");
    let out = play(&bot, &kai, "lofi beats to study", NOW);
    assert!(out.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Resolve { query, by, voice }, .. } if query == "lofi beats to study" && by == "1" && voice == VC)), "{out:?}");
    // what it found is queued behind the station
    let found = tracks_from_ytdlp(&json!({ "extractor_key": "YoutubeSearch", "entries": [{ "id": "xyz", "title": "Lofi Beats", "channel": "Ghost FM", "duration": 185.0, "url": "https://www.youtube.com/watch?v=xyz" }] }), 100).unwrap();
    let out = bot.on_music_found(G, 0, "1", Ok(found), NOW);
    assert!(said(&out[0]).contains("Lofi Beats"), "{out:?}");
    bot.players.with(G, |p| assert_eq!(p.queue.len(), 1));
}

#[test]
fn reading_what_yt_dlp_says() {
    // one video
    let one = tracks_from_ytdlp(&json!({ "title": "Midnight Drive (Official Video)", "uploader": "Lo-Fi Ghost", "duration": 187.4, "webpage_url": "https://www.youtube.com/watch?v=abc", "extractor_key": "Youtube", "thumbnail": "https://i.ytimg.com/vi/abc/maxresdefault.jpg" }), 100).unwrap();
    assert_eq!(one.len(), 1);
    let t = &one[0];
    assert_eq!(
        (t.title.as_str(), t.artist.as_deref(), t.seconds, t.source.as_str()),
        ("Midnight Drive (Official Video)", Some("Lo-Fi Ghost"), Some(187), "media")
    );
    assert_eq!(t.page.as_deref(), Some("https://www.youtube.com/watch?v=abc"));
    assert_eq!(t.site.as_deref(), Some("Youtube"));
    // YouTube's own always-there cover, not the "best" one yt-dlp lists, which many music uploads don't have
    assert_eq!(t.art.as_deref(), Some("https://i.ytimg.com/vi/abc/hqdefault.jpg"));
    for (url, id) in [
        ("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=x", Some("dQw4w9WgXcQ")),
        ("https://youtu.be/dQw4w9WgXcQ?t=3", Some("dQw4w9WgXcQ")),
        ("https://music.youtube.com/watch?v=dQw4w9WgXcQ", Some("dQw4w9WgXcQ")),
        ("https://m.youtube.com/shorts/dQw4w9WgXcQ", Some("dQw4w9WgXcQ")),
        ("https://example.com/watch?v=dQw4w9WgXcQ", None),
        ("https://www.youtube.com/watch?v=<script>", None),
    ] {
        assert_eq!(gb_core::music::youtube_id(url).as_deref(), id, "{url}");
    }
    // live streams and very long videos are turned down in words
    assert!(tracks_from_ytdlp(&json!({ "title": "Live", "is_live": true, "webpage_url": "https://x.example/1" }), 100)
        .unwrap_err()
        .contains("Live streams"));
    assert!(tracks_from_ytdlp(
        &json!({ "title": "Long", "duration": 20000, "webpage_url": "https://x.example/1" }),
        100
    )
    .unwrap_err()
    .contains("too long"));
    // a playlist, flat: YouTube entries without a page get one, the cap is kept, and live entries are skipped
    let list = json!({ "extractor_key": "YoutubeTab", "entries": [
        { "id": "a1", "title": "One", "duration": 100 },
        { "id": "a2", "title": "Two", "live_status": "is_live" },
        { "id": "a3", "title": "Three", "url": "https://www.youtube.com/watch?v=a3" },
        null,
        { "id": "a4", "title": "Four" }
    ] });
    let got = tracks_from_ytdlp(&list, 2).unwrap();
    assert_eq!(got.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), vec!["One", "Three"]);
    assert_eq!(got[0].page.as_deref(), Some("https://www.youtube.com/watch?v=a1"));
    assert_eq!(got[0].art.as_deref(), Some("https://i.ytimg.com/vi/a1/hqdefault.jpg"));
    // nothing playable
    assert!(tracks_from_ytdlp(&json!({ "entries": [] }), 10).is_err());
    // cover pictures only come from the allowed picture servers
    assert!(safe_art("https://i.ytimg.com/vi/x/hq.jpg").is_some());
    assert!(safe_art("https://i.ytimg.com.evil.example/x.jpg").is_none());
    assert!(safe_art("http://i.ytimg.com/x.jpg").is_none());
    assert!(safe_art("https://tracker.example/x.png").is_none());
}

fn sub(bot: &Bot, who: &Member, name: &str, args: &[(&str, &str)], at: i64) -> Vec<Action> {
    let ev = CommandEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: who.clone(),
        name: "music".into(),
        sub: Some(name.into()),
        args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        at_ms: at,
        from_form: true,
        ..Default::default()
    };
    bot.on_command(&ev, &|_| None, &mut |lo, _| lo)
}
fn slot_of(actions: &[Action]) -> Option<usize> {
    actions.iter().find_map(|a| match a {
        Action::Music { cmd: MusicCmd::Play { .. }, slot } => Some(*slot),
        _ => None,
    })
}

#[test]
fn more_music_bots_move_seek_and_the_extra_commands() {
    let (_tmp, bot) = bot();
    let (kai, rowan) = (member("1"), member("2"));
    let (vc2, vc3) = ("800000000000000098", "800000000000000097");
    // a helper music bot is in the server
    bot.directory.set_helpers(vec![gb_core::bot::Helper { slot: 1, name: "Music Two".into(), id: "300".into() }]);
    bot.directory.helper_in(G, 1, true);
    bot.on_voice(G, &kai, Some(VC), true);
    bot.on_voice(G, &rowan, Some(vc2), true);
    // Kai's song goes to the main bot, Rowan's (in another channel) to the free helper
    assert_eq!(slot_of(&play(&bot, &kai, "https://example.com/a.mp3", NOW)), Some(0));
    let out = play(&bot, &rowan, "https://example.com/b.mp3", NOW + 1000);
    assert_eq!(slot_of(&out), Some(1), "{out:?}");
    // the helper has its own player card and buttons
    assert!(bot.players.with(&gb_core::music::slot_key(G, 1), |p| p.voice.clone()).as_deref() == Some(vc2));
    assert!(said(&sub(&bot, &rowan, "now", &[], NOW + 2000)[0]).contains("mu~1:skip"));
    // a third person with no free bot is told so, not given someone else's music
    let third = member("3");
    bot.on_voice(G, &third, Some(vc3), true);
    assert!(said(&play(&bot, &third, "https://example.com/c.mp3", NOW + 3000)[0]).contains("busy"));
    // the bots list names both
    let list = said(&sub(&bot, &kai, "voice bots", &[], NOW + 3500)[0]);
    assert!(list.contains("The main bot") && list.contains("Music Two"), "{list}");

    // moving the bot: Kai steers his own bot to another channel; the sound is asked to move, the player follows
    let moved = sub(&bot, &kai, "voice move", &[("channel", vc3)], NOW + 4000);
    assert!(said(&moved[0]).contains("Moving to"), "{moved:?}");
    assert!(moved
        .iter()
        .any(|a| matches!(a, Action::Music { cmd: MusicCmd::Move { voice }, slot: 0 } if voice == vc3)));
    assert_eq!(bot.players.with(G, |p| p.voice.clone()).as_deref(), Some(vc3));
    assert!(said(&sub(&bot, &kai, "voice move", &[("channel", vc3)], NOW + 4100)[0]).contains("already in"));
    // somebody who is not allowed cannot drag a busy bot away (Rowan has company in his channel now)
    bot.on_voice(G, &member("4"), Some(vc2), true);
    assert!(said(&sub(&bot, &rowan, "voice move", &[("channel", VC)], NOW + 4200)[0]).contains("Only a DJ"));
    // a moderator dragging the bot by hand: the voice layer reports it and the player follows
    bot.on_music(G, 0, Heard::Moved(VC.into()), NOW + 4300);
    assert_eq!(bot.players.with(G, |p| p.voice.clone()).as_deref(), Some(VC));

    // seek, forward, rewind keep the progress bar right
    bot.players.with(G, |p| {
        if let Some(t) = p.now.as_mut() {
            t.seconds = Some(200);
        }
    });
    let s = sub(&bot, &kai, "seek", &[("time", "1:30")], NOW + 10_000);
    assert!(s.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Seek(90), .. })), "{s:?}");
    let f = sub(&bot, &kai, "forward", &[("seconds", "30")], NOW + 10_000);
    assert!(f.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Seek(120), .. })), "{f:?}");
    assert!(said(&sub(&bot, &kai, "seek", &[("time", "9:00")], NOW + 10_000)[0]).contains("past the end"));
    assert!(said(&sub(&bot, &kai, "seek", &[("time", "soon")], NOW + 10_000)[0]).contains("Say a time"));

    // play next goes to the front; remove and clear work on the queue
    play(&bot, &kai, "https://example.com/second.mp3", NOW + 11_000);
    play(&bot, &kai, "https://example.com/third.mp3", NOW + 11_100);
    sub(&bot, &kai, "playnext", &[("song", "https://example.com/urgent.mp3")], NOW + 11_200);
    let first = bot.players.with(G, |p| p.queue.first().map(|t| t.title.clone())).unwrap();
    assert_eq!(first, "urgent");
    assert!(said(&sub(&bot, &kai, "remove", &[("position", "1")], NOW + 11_300)[0]).contains("Removed"));
    assert!(said(&sub(&bot, &kai, "clear", &[], NOW + 11_400)[0]).contains("Cleared 2"));
    // pause and resume say what happened
    assert!(said(&sub(&bot, &kai, "pause", &[], NOW + 12_000)[0]).contains("Paused"));
    assert!(said(&sub(&bot, &kai, "resume", &[], NOW + 12_100)[0]).contains("Playing again"));
    assert!(said(&sub(&bot, &kai, "resume", &[], NOW + 12_200)[0]).contains("already playing"));
    // 24/7: the bot does not leave when nothing plays
    bot.players.with(G, |p| {
        p.now = None;
        p.idle_since = Some(NOW);
    });
    let admin = Member { perms: 1 << 4, ..member("9") };
    assert!(said(&sub(&bot, &admin, "voice stay", &[("on", "yes")], NOW + 13_000)[0]).contains("stay in voice"));
    assert!(bot
        .on_music_tick(NOW + 9_000_000)
        .iter()
        .all(|(_, a)| !matches!(a, Action::Music { cmd: MusicCmd::Leave, .. })));
}

fn music_cmd(bot: &Bot, who: &Member, sub: &str, args: &[(&str, &str)], at: i64) -> Vec<Action> {
    let ev = CommandEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: who.clone(),
        name: "music".into(),
        sub: Some(sub.into()),
        args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        at_ms: at,
        from_form: true,
        ..Default::default()
    };
    bot.on_command(&ev, &|_| None, &mut |lo, _| lo)
}

#[test]
fn listeners_can_vote_to_skip_when_the_server_allows_it() {
    let (_tmp, bot) = bot();
    let (kai, rowan, ada, outsider) = (member("1"), member("2"), member("3"), member("4"));
    for m in [&kai, &rowan, &ada] {
        bot.on_voice(G, m, Some(VC), true);
    }
    play(&bot, &kai, "https://example.com/a.mp3", NOW);
    play(&bot, &kai, "https://example.com/b.mp3", NOW + 1);
    // off by default: only the person who added it (or a DJ) can skip
    assert!(said(&music_cmd(&bot, &rowan, "skip", &[], NOW + 2)[0]).contains("Only the person who added"));
    bot.settings.set(G, "music", "voteSkip", &json!(true)).unwrap();
    // three people listen, half must agree: two votes
    assert!(said(&music_cmd(&bot, &outsider, "voteskip", &[], NOW + 3)[0]).contains("Join the voice channel"));
    assert!(said(&music_cmd(&bot, &rowan, "voteskip", &[], NOW + 4)[0]).contains("**1** of **2**"));
    assert!(
        said(&music_cmd(&bot, &rowan, "voteskip", &[], NOW + 5)[0]).contains("**1** of **2**"),
        "the same person votes once"
    );
    let out = music_cmd(&bot, &ada, "voteskip", &[], NOW + 6);
    assert!(said(&out[0]).contains("Skipped"), "{out:?}");
    assert_eq!(played(&out).map(|p| p.1), Some("b".to_string()), "the next song starts");
}

#[test]
fn favourites_are_saved_per_member() {
    let (_tmp, bot) = bot();
    let (kai, rowan) = (member("1"), member("2"));
    bot.on_voice(G, &kai, Some(VC), true);
    assert!(said(&music_cmd(&bot, &kai, "favorite add", &[], NOW)[0]).contains("Nothing is playing"));
    play(&bot, &kai, "https://example.com/music/Morning%20Song.mp3", NOW);
    let saved = music_cmd(&bot, &kai, "favorite add", &[], NOW + 1);
    assert!(said(&saved[0]).contains("Saved **Morning Song**"), "{saved:?}");
    assert!(said(&music_cmd(&bot, &kai, "favorite add", &[], NOW + 2)[0]).contains("already in your favorites"));
    assert!(said(&music_cmd(&bot, &kai, "favorite list", &[], NOW + 3)[0]).contains("1. **Morning Song**"));
    assert!(said(&music_cmd(&bot, &rowan, "favorite list", &[], NOW + 3)[0]).contains("no favorites yet"));
    // playing one asks for it again (it is queued behind what is playing)
    let again = music_cmd(&bot, &kai, "favorite play", &[("number", "1")], NOW + 4);
    assert!(said(&again[0]).contains("queue") || said(&again[0]).contains("Playing"), "{again:?}");
    assert!(
        said(&music_cmd(&bot, &kai, "favorite play", &[("number", "9")], NOW + 5)[0]).contains("don't have a favorite")
    );
    assert!(said(&music_cmd(&bot, &kai, "favorite remove", &[("number", "1")], NOW + 6)[0])
        .contains("Removed **Morning Song**"));
    assert!(said(&music_cmd(&bot, &kai, "favorite list", &[], NOW + 7)[0]).contains("no favorites yet"));
}

#[test]
fn the_launcher_sees_the_player_and_controls_it() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.directory.set_bot_owner(Some("900000000000000009".into()));
    // nothing playing: what is shown is empty, and controls say so
    let empty = bot.music_view(G, NOW);
    assert!(empty["now"].is_null() && empty["queue_total"] == 0 && empty["volume"].as_i64().is_some());
    assert!(bot.music_do(G, "skip", None, NOW).unwrap_err().contains("Nothing is playing"));
    assert!(bot.music_do(G, "dance", None, NOW).is_err());

    bot.on_voice(G, &kai, Some(VC), true);
    play(&bot, &kai, "https://example.com/music/Morning%20Song.mp3", NOW);
    play(&bot, &kai, "https://example.com/b.ogg", NOW + 1000);
    play(&bot, &kai, "https://example.com/c.ogg", NOW + 2000);
    assert!(bot.music_view(G, NOW + 5_000)["position"].is_null(), "no clock before the song has begun");
    let first = uid_playing(&bot);
    bot.on_music(G, 0, Heard::Started(first), NOW);
    let v = bot.music_view(G, NOW + 30_000);
    assert_eq!(
        (v["now"]["title"].as_str(), v["queue_total"].as_i64(), v["paused"].as_bool(), v["position"].as_i64()),
        (Some("Morning Song"), Some(2), Some(false), Some(30))
    );

    // pausing holds the clock; playing again lets it run
    let (said, rest) = bot.music_do(G, "pause", None, NOW + 30_000).unwrap();
    assert!(said.contains("Paused") && rest.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Pause, .. })));
    assert_eq!(bot.music_view(G, NOW + 90_000)["position"].as_i64(), Some(30));
    bot.music_do(G, "pause", None, NOW + 90_000).unwrap();

    // volume is kept and sent to the voice layer; remove takes one song off the queue
    let (_, rest) = bot.music_do(G, "volume", Some(35), NOW + 91_000).unwrap();
    assert!(rest.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Volume(35), .. })));
    assert_eq!(bot.music_view(G, NOW + 91_000)["volume"].as_i64(), Some(35));
    assert!(bot.music_do(G, "remove", Some(9), NOW).unwrap_err().contains("no song"));
    bot.music_do(G, "remove", Some(1), NOW + 92_000).unwrap();
    assert_eq!(bot.music_view(G, NOW + 92_000)["queue_total"].as_i64(), Some(1));

    // skipping asks the voice layer to stop this song and move to the next
    let (said, rest) = bot.music_do(G, "skip", None, NOW + 93_000).unwrap();
    assert!(said.contains("Skipped") && rest.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Stop, .. })));
    assert_eq!(bot.music_view(G, NOW + 94_000)["queue_total"].as_i64(), Some(0));
}

#[test]
fn the_launchers_music_page_keeps_playlists_and_runs_the_queue() {
    let (_tmp, bot) = bot();
    bot.directory.set_bot_owner(Some("900000000000000009".into()));
    bot.directory.set_channels(
        G,
        vec![
            gb_core::bot::Named { id: VC.into(), name: "Lounge".into(), kind: "voice", parent: String::new() },
            gb_core::bot::Named { id: CH.into(), name: "chat".into(), kind: "text", parent: String::new() },
        ],
    );
    let ask = |kind: &str, name: &str, args: serde_json::Value, at: i64| bot.music_api(G, kind, name, &args, at);

    // the first view lists voice channels (not text ones), playlists, and what can be played
    let (v, _) = ask("view", "player", json!({}), NOW).unwrap();
    assert_eq!(
        (v["connected"].as_bool(), v["voiceChannels"].as_array().map(Vec::len), v["limits"]["playlistSongs"].as_i64()),
        (Some(false), Some(1), Some(300))
    );
    assert!(ask("action", "add", json!({ "link": "https://example.com/a.mp3" }), NOW)
        .unwrap_err()
        .contains("voice channel"));
    // the page is told which call the person looking at it is in, so playing can join that one
    assert!(v["myChannel"].is_null(), "nobody asked as anyone");
    bot.directory.set_voice(G, "900000000000000009", Some(VC));
    let (mine, _) = ask("view", "player", json!({ "me": "900000000000000009" }), NOW).unwrap();
    assert_eq!((mine["myChannel"].as_str(), mine["myChannelName"].as_str()), (Some(VC), Some("Lounge")));
    let (other, _) = ask("view", "player", json!({ "me": "900000000000000010" }), NOW).unwrap();
    assert!(other["myChannel"].is_null(), "someone who is not in a call has none");
    bot.directory.set_voice(G, "900000000000000009", None);

    // adding a link to an audio file joins the chosen channel and starts it; a second waits
    let (r, acts) = ask("action", "add", json!({ "link": "https://example.com/a.mp3", "channelId": VC }), NOW).unwrap();
    assert_eq!(r["added"], 1);
    assert!(
        acts.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Join { .. }, .. })) && played(&acts).is_some(),
        "{acts:?}"
    );
    ask("action", "add", json!({ "link": "https://example.com/b.mp3" }), NOW + 1000).unwrap();
    ask("action", "add", json!({ "link": "https://example.com/c.mp3", "where": "next" }), NOW + 2000).unwrap();
    let (s, _) = ask("view", "player", json!({}), NOW + 3000).unwrap();
    assert_eq!(
        (
            s["connected"].as_bool(),
            s["current"]["title"].as_str(),
            s["queueLength"].as_i64(),
            s["queue"][0]["title"].as_str()
        ),
        (Some(true), Some("a"), Some(2), Some("c"))
    );

    // queue changes: move the last song to the top, then remove it
    let b = s["queue"][1]["uid"].as_str().unwrap().to_string();
    let (s, _) = ask("action", "queue", json!({ "op": "top", "uid": b }), NOW + 4000).unwrap();
    assert_eq!(s["queue"][0]["title"], "b");
    let (s, _) = ask("action", "queue", json!({ "op": "remove", "uid": b }), NOW + 5000).unwrap();
    assert_eq!(s["queueLength"], 1);
    assert!(ask("action", "queue", json!({ "op": "remove", "uid": b }), NOW + 6000)
        .unwrap_err()
        .contains("not in the queue"));

    // a playlist is saved from the queue, renamed, played, and deleted
    let (r, _) =
        ask("action", "playlist", json!({ "op": "create", "name": "  Road   trip ", "fromQueue": true }), NOW + 7000)
            .unwrap();
    assert_eq!((r["added"].as_i64(), r["playlist"]["name"].as_str()), (Some(2), Some("Road trip")));
    let id = r["playlist"]["id"].as_str().unwrap().to_string();
    assert!(ask("action", "playlist", json!({ "op": "create", "name": "" }), NOW).unwrap_err().contains("name"));
    let (r, _) = ask("action", "playlist", json!({ "op": "rename", "id": id, "name": "Drive" }), NOW + 8000).unwrap();
    assert_eq!(r["playlist"]["name"], "Drive");
    let first =
        ask("view", "playlist", json!({ "id": id }), NOW).unwrap().0["tracks"][0]["id"].as_str().unwrap().to_string();
    let (r, _) =
        ask("action", "playlist", json!({ "op": "move", "id": id, "trackId": first, "to": 1 }), NOW + 9000).unwrap();
    assert_eq!(r["playlist"]["tracks"][1]["id"], json!(first));
    let (_, acts) = ask("action", "playlist", json!({ "op": "play", "id": id }), NOW + 10_000).unwrap();
    assert!(
        acts.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Stop, .. })) && played(&acts).is_some(),
        "{acts:?}"
    );
    let (s, _) = ask("view", "player", json!({}), NOW + 11_000).unwrap();
    assert_eq!(s["queueLength"], 1, "the queue was replaced by the playlist");
    ask("action", "playlist", json!({ "op": "remove", "id": id, "trackId": first }), NOW + 12_000).unwrap();
    assert_eq!(ask("view", "playlist", json!({ "id": id }), NOW).unwrap().0["count"], 1);
    ask("action", "playlist", json!({ "op": "delete", "id": id }), NOW + 13_000).unwrap();
    assert!(ask("view", "playlist", json!({ "id": id }), NOW).unwrap_err().contains("deleted"));

    // searching: a station's name is found; a site search needs the lookup program, and says so
    bot.settings.set(G, "music", "stations", &json!(["Lofi Radio | https://radio.example.com/lofi"])).unwrap();
    let (r, _) = ask("action", "search", json!({ "q": "lofi" }), NOW).unwrap();
    assert_eq!(r["results"][0]["title"], "Lofi Radio");
    // one search result is added to a playlist by its single "token" (the page sends it that way), and can start a playlist
    let token = r["results"][0]["token"].as_str().unwrap().to_string();
    let (made, _) = ask("action", "playlist", json!({ "op": "create", "name": "Chill" }), NOW).unwrap();
    let pid = made["playlist"]["id"].as_str().unwrap().to_string();
    let (r2, _) = ask("action", "playlist", json!({ "op": "add", "id": pid, "token": token }), NOW + 1).unwrap();
    assert_eq!((r2["added"].as_i64(), r2["playlist"]["count"].as_i64()), (Some(1), Some(1)), "{r2}");
    let (r3, _) =
        ask("action", "playlist", json!({ "op": "create", "name": "From a result", "token": token }), NOW + 2).unwrap();
    assert_eq!(r3["added"], 1);
    assert!(ask("action", "playlist", json!({ "op": "add", "id": pid }), NOW + 3)
        .unwrap_err()
        .contains("at least one song"));
    assert!(ask("action", "search", json!({ "q": "never gonna give you up" }), NOW)
        .unwrap_err()
        .contains("not in the launcher yet"));
    assert!(ask("action", "playlist", json!({ "op": "import", "link": "https://x" }), NOW)
        .unwrap_err()
        .contains("not in the launcher yet"));
    // the player can be stopped, and the volume and seek obey the same rules as the buttons
    let (_, acts) = ask("action", "control", json!({ "do": "stop" }), NOW + 14_000).unwrap();
    assert!(acts.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Leave, .. })));
}

#[test]
fn site_searches_and_imports_follow_the_media_switch_and_keep_what_was_found() {
    use gb_core::music::Track;
    let (_tmp, bot) = bot();
    bot.directory.set_bot_owner(Some("900000000000000009".into()));
    // a name search on a music site is off until the bot's owner turns media links on; a playlist link can always be read
    assert!(bot.music_site_search_ok(G, "never gonna give you up").unwrap_err().contains("off in this server"));
    assert!(bot.music_site_search_ok(G, "https://www.youtube.com/playlist?list=abc").is_ok());
    // Spotify, Apple Music, Deezer, Pandora and the rest are read like any other link (they play once media links are on)
    for link in [
        "https://open.spotify.com/playlist/x",
        "https://music.apple.com/us/album/a/1",
        "https://www.deezer.com/track/1",
        "https://www.pandora.com/artist/a/b/c/TRabc",
        "https://tidal.com/browse/track/1",
    ] {
        assert!(bot.music_site_search_ok(G, link).is_ok(), "{link}");
    }
    let songs = vec![
        Track {
            title: "One".into(),
            source: "media".into(),
            page: Some("https://www.youtube.com/watch?v=1".into()),
            ..Default::default()
        },
        Track {
            title: "Two".into(),
            source: "media".into(),
            page: Some("https://www.youtube.com/watch?v=2".into()),
            ..Default::default()
        },
    ];
    // results carry a token each, and say plainly that they cannot play yet
    let found = bot.music_results(G, &songs, Some("Road trip"));
    assert_eq!(
        (found["results"].as_array().map(Vec::len), found["list"]["name"].as_str(), found["list"]["count"].as_i64()),
        (Some(2), Some("Road trip"), Some(2))
    );
    assert!(found["note"].as_str().unwrap().contains("media links"));
    let tokens: Vec<String> =
        found["results"].as_array().unwrap().iter().map(|r| r["token"].as_str().unwrap().to_string()).collect();
    // a found song can be saved to a playlist by its token
    let (r, _) = bot
        .music_api(G, "action", "playlist", &json!({ "op": "create", "name": "Found", "tokens": tokens }), NOW)
        .unwrap();
    assert_eq!(r["added"], 2);
    // an imported list becomes a playlist of its own, with its songs in order
    let imported = bot.music_import(G, "Road trip", &songs, NOW + 1000).unwrap();
    assert_eq!(
        (
            imported["added"].as_i64(),
            imported["playlist"]["name"].as_str(),
            imported["playlist"]["tracks"][1]["title"].as_str()
        ),
        (Some(2), Some("Road trip"), Some("Two"))
    );
    assert!(bot.music_import(G, "Empty", &[], NOW).is_err());
}

#[test]
fn autoplay_brings_an_earlier_song_round_when_the_queue_runs_out() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    play(&bot, &kai, "https://example.com/a.mp3", NOW);
    play(&bot, &kai, "https://example.com/b.mp3", NOW + 1);
    // off by default: the queue ends and nothing more is asked for
    let first = uid_playing(&bot);
    let out = bot.on_music(G, 0, Heard::Ended(first), NOW + 100);
    assert_eq!(played(&out).map(|p| p.1), Some("b".to_string()));
    let second = uid_playing(&bot);
    assert!(played(&bot.on_music(G, 0, Heard::Ended(second), NOW + 200)).is_none(), "autoplay is off");
    // on: when b ends, the only other song played earlier (a) comes back, and when a ends, b does
    bot.settings.set(G, "music", "autoplay", &json!(true)).unwrap();
    play(&bot, &kai, "https://example.com/b.mp3", NOW + 300);
    let b = uid_playing(&bot);
    let out = bot.on_music(G, 0, Heard::Ended(b), NOW + 400);
    let again = played(&out).map(|p| p.1);
    assert!(again.as_deref().is_some_and(|t| t == "a"), "{again:?}");
    // a song that fails does not autoplay another one over the problem
    let a = uid_playing(&bot);
    assert!(played(&bot.on_music(G, 0, Heard::Failed(a, "nope".into()), NOW + 500)).is_none());
}

#[test]
fn a_radio_stream_that_drops_is_picked_up_again_a_few_times_and_a_good_stretch_starts_the_count_over() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    bot.settings.set(G, "music", "stations", &json!(["Lofi Ghost | https://radio.example.com/live"])).unwrap();
    assert_eq!(played(&play(&bot, &kai, "lofi ghost", NOW)).map(|p| p.1), Some("Lofi Ghost".to_string()));
    // the stream drops again and again: the same station is asked for each time, but not for ever
    for i in 0..6 {
        let uid = uid_playing(&bot);
        let out = bot.on_music(G, 0, Heard::Failed(uid, "connection reset".into()), NOW + 1000 * (i + 1));
        assert_eq!(played(&out).map(|p| p.1), Some("Lofi Ghost".to_string()), "pick-up {i}: {out:?}");
        assert!(
            !out.iter().any(|a| matches!(a, Action::Flash { .. }) && said(a).contains("Couldn't play")),
            "no noise while reconnecting"
        );
    }
    let uid = uid_playing(&bot);
    let out = bot.on_music(G, 0, Heard::Failed(uid, "connection reset".into()), NOW + 20_000);
    assert!(played(&out).is_none(), "after six tries it gives up");
    // a station that plays properly starts the count over
    play(&bot, &kai, "lofi ghost", NOW + 30_000);
    let uid = uid_playing(&bot);
    bot.on_music(G, 0, Heard::Started(uid), NOW + 31_000);
    let uid = uid_playing(&bot);
    assert_eq!(
        played(&bot.on_music(G, 0, Heard::Ended(uid), NOW + 40_000)).map(|p| p.1),
        Some("Lofi Ghost".to_string())
    );
}

#[test]
fn the_sound_filter_is_a_setting_that_rides_along_with_each_song_and_follows_the_same_rules_as_volume() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    let set = |who: &Member, filter: &str| {
        let ev = CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            name: "music".into(),
            sub: Some("sound filter".into()),
            args: [("filter".to_string(), filter.to_string())].into(),
            at_ms: NOW,
            from_form: false,
            ..Default::default()
        };
        bot.on_command(&ev, &|_| None, &mut |lo, _| lo)
    };
    let filter_of = |out: &[Action]| {
        out.iter().find_map(|a| match a {
            Action::Music { cmd: MusicCmd::Play { filter, .. }, .. } => Some(filter.clone()),
            _ => None,
        })
    };
    // nobody is playing yet, so Kai may set it
    assert!(said(&set(&kai, "nightcore")[0]).contains("Nightcore"));
    assert_eq!(filter_of(&play(&bot, &kai, "https://example.com/a.mp3", NOW)).as_deref(), Some("nightcore"));
    // the launcher shows it and can change it
    assert_eq!(bot.music_view(G, NOW)["filter"], "nightcore");
    let (_, rest) = bot.music_do(G, "filter", Some(1), NOW + 1000).unwrap();
    assert_eq!(bot.music_view(G, NOW)["filter"], "bassboost");
    assert!(rest.iter().all(|a| !matches!(a, Action::Music { cmd: MusicCmd::Play { .. }, .. })));
    // something it does not know means off
    set(&kai, "echo");
    assert_eq!(bot.music_view(G, NOW)["filter"], "off");
    // with a song on, a stranger cannot change what everyone hears
    set(&kai, "slowed");
    let stranger = member("2");
    bot.on_voice(G, &stranger, Some(VC), true);
    assert!(said(&set(&stranger, "off")[0]).contains("Only a DJ"));
    assert_eq!(bot.music_view(G, NOW)["filter"], "slowed");
}

fn press(bot: &Bot, who: &Member, id: &str, at: i64) -> Vec<Action> {
    let ev = gb_core::ButtonEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: who.clone(),
        id: id.into(),
        at_ms: at,
        ..Default::default()
    };
    bot.on_button(&ev, &|_| None, &mut |lo, _| lo)
}
fn form_id(out: &[Action]) -> Option<String> {
    out.iter().find_map(|a| match a {
        Action::Form { id, .. } => Some(id.clone()),
        _ => None,
    })
}

#[test]
fn one_player_for_every_music_bot_reads_who_pressed_and_sends_a_free_bot_to_them() {
    let (_tmp, bot) = bot();
    let (kai, rowan, third, nobody) = (member("1"), member("2"), member("3"), member("4"));
    let (vc2, vc3) = ("800000000000000098", "800000000000000097");
    bot.directory.set_helpers(vec![gb_core::bot::Helper { slot: 1, name: "Music Two".into(), id: "300".into() }]);
    bot.directory.helper_in(G, 1, true);
    bot.on_voice(G, &kai, Some(VC), true);
    bot.on_voice(G, &rowan, Some(vc2), true);
    bot.on_voice(G, &third, Some(vc3), true);
    // Kai is alone in the call with the main bot, and it is playing his song
    assert_eq!(slot_of(&play(&bot, &kai, "https://example.com/a.mp3", NOW)), Some(0));
    // Rowan, in a different call, cannot stop it; he is told to press Add for his own music
    let no = said(&press(&bot, &rowan, "mu:stop", NOW + 1000)[0]);
    assert!(no.contains("No music is playing in your voice channel") && no.contains("Add"), "{no}");
    assert!(
        bot.players.with(&gb_core::music::slot_key(G, 0), |p| p.now.is_some() || !p.queue.is_empty()),
        "Kai's queue is untouched"
    );
    // Kai can still control his own
    assert!(
        matches!(press(&bot, &kai, "mu:pause", NOW + 1500)[0], Action::Update { .. }),
        "Kai can pause his own player"
    );
    // Add on the same (main) player opens the popup for the FREE helper, so Rowan's songs play in Rowan's call
    assert_eq!(form_id(&press(&bot, &rowan, "mu:add", NOW + 2000)).as_deref(), Some("mu~1:add"));
    assert_eq!(slot_of(&play(&bot, &rowan, "https://example.com/b.mp3", NOW + 3000)), Some(1));
    // the main player's buttons now work on the helper for Rowan: his Pause pauses his music, not Kai's
    press(&bot, &kai, "mu:pause", NOW + 3200); // Kai plays again
    let out = press(&bot, &rowan, "mu:pause", NOW + 3500);
    assert!(matches!(out[0], Action::Update { .. }), "{out:?}");
    assert!(bot.players.with(&gb_core::music::slot_key(G, 1), |p| p.paused_at.is_some()), "Rowan's music paused");
    assert!(bot.players.with(&gb_core::music::slot_key(G, 0), |p| p.paused_at.is_none()), "Kai's music keeps playing");
    // the pressed message keeps the main card, which lists what the helper plays and where
    let Action::Update { card } = &out[0] else { unreachable!() };
    let main = card.to_discord().unwrap().to_string();
    assert!(
        main.contains("Also playing") && main.contains(vc2) && main.contains("mu:skip") && !main.contains("mu~1:"),
        "{main}"
    );
    assert!(!main.contains("mu:start"), "no Start mine button any more");
    // a third person with no free bot is told so straight away, not given someone else's music
    let busy = said(&press(&bot, &third, "mu:add", NOW + 4000)[0]);
    assert!(busy.contains("busy"), "{busy}");
    // a Start mine button on an older message works like Add
    assert_eq!(form_id(&press(&bot, &rowan, "mu:start", NOW + 5000)).as_deref(), Some("mu~1:add"));
    // someone who is not in any voice channel is asked to join one when they try to add a song
    let out = press(&bot, &nobody, "mu:add", NOW + 6000);
    let ev = gb_core::FormEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: nobody.clone(),
        id: form_id(&out).unwrap(),
        values: [("song".to_string(), "https://example.com/c.mp3".to_string())].into(),
        at_ms: NOW + 6100,
        ..Default::default()
    };
    assert!(said(&bot.on_form(&ev, &|_| None, &mut |lo, _| lo)[0]).contains("Join a voice channel"));
}

#[test]
fn with_no_helper_bot_add_from_another_call_explains_that_a_second_bot_is_needed() {
    let (_tmp, bot) = bot();
    let (kai, rowan) = (member("1"), member("2"));
    bot.on_voice(G, &kai, Some(VC), true);
    bot.on_voice(G, &rowan, Some("800000000000000098"), true);
    play(&bot, &kai, "https://example.com/a.mp3", NOW);
    let said_ = said(&press(&bot, &rowan, "mu:add", NOW + 1000)[0]);
    assert!(said_.contains("already playing") && said_.contains("Music bots"), "{said_}");
}

#[test]
fn the_request_channel_queues_what_people_type_and_says_why_when_it_cant() {
    let (_tmp, bot) = bot();
    let (kai, away) = (member("1"), member("2"));
    bot.settings.set(G, gb_core::music::MODULE, "requestChannel", &json!(CH)).unwrap();
    bot.on_voice(G, &kai, Some(VC), true);
    let msg = |who: &Member, text: &str, id: &str| gb_core::MessageEvent {
        guild: G.into(),
        place: Place::channel(CH),
        author: who.clone(),
        id: id.into(),
        text: text.into(),
        at_ms: NOW,
        ..Default::default()
    };
    let out = bot.on_message(&msg(&kai, "https://example.com/song.mp3", "m1"), &mut |lo, _| lo);
    assert!(out.iter().any(|a| matches!(a, Action::React { emoji, .. } if emoji == "🎵")), "{out:?}");
    assert_eq!(slot_of(&out), Some(0));
    // someone not in voice gets a ❌ and the reason, in the channel
    let out = bot.on_message(&msg(&away, "https://example.com/other.mp3", "m2"), &mut |lo, _| lo);
    assert!(out.iter().any(|a| matches!(a, Action::React { emoji, .. } if emoji == "❌")));
    assert!(
        out.iter()
            .any(|a| matches!(a, Action::Send { card, .. } if card.lines.join(" ").contains("Join a voice channel"))),
        "{out:?}"
    );
    // other channels are left alone
    let mut elsewhere = msg(&kai, "https://example.com/x.mp3", "m3");
    elsewhere.place = Place::channel("800000000000000055");
    assert!(slot_of(&bot.on_message(&elsewhere, &mut |lo, _| lo)).is_none());
}

#[test]
fn the_queue_carries_on_after_a_restart_from_where_the_song_was() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("eclipse.db");
    {
        let bot = Bot::new(Store::create(&path).unwrap());
        bot.on_server(G, "Ghost Town");
        let kai = member("1");
        bot.on_voice(G, &kai, Some(VC), true);
        play(&bot, &kai, "https://example.com/a.mp3", NOW);
        play(&bot, &kai, "https://example.com/b.mp3", NOW + 100);
        let uid = uid_playing(&bot);
        bot.on_music(G, 0, Heard::Started(uid), NOW + 1000);
        bot.on_music_tick(NOW + 61_000); // a minute in: written down
    }
    // the bot starts again five minutes later
    let bot = Bot::new(Store::open(&path).unwrap());
    let out = bot.on_started(NOW + 300_000);
    let play_again = out.iter().find_map(|(_, a)| match a {
        Action::Music { cmd: MusicCmd::Play { voice, track, .. }, slot: 0 } => {
            Some((voice.clone(), track.title.clone()))
        }
        _ => None,
    });
    assert_eq!(play_again, Some((VC.to_string(), "a".to_string())), "{out:?}");
    assert_eq!(bot.players.with(G, |p| p.queue.len()), 1, "the next song is still queued");
    // once it starts, it jumps to where it was
    let uid = uid_playing(&bot);
    let started = bot.on_music(G, 0, Heard::Started(uid), NOW + 301_000);
    assert!(started.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Seek(60), .. })), "{started:?}");
    // and it is only picked up once
    assert!(bot
        .on_started(NOW + 302_000)
        .iter()
        .all(|(_, a)| !matches!(a, Action::Music { cmd: MusicCmd::Play { .. }, .. })));
}

#[test]
fn pause_carries_on_when_paused_and_seek_takes_plus_and_minus() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    play(&bot, &kai, "https://example.com/a.mp3", NOW);
    bot.players.with(G, |p| {
        if let Some(t) = p.now.as_mut() {
            t.seconds = Some(300);
        }
        p.started_ms = NOW - 60_000;
    });
    assert!(said(&sub(&bot, &kai, "pause", &[], NOW)[0]).contains("Paused"));
    assert!(said(&sub(&bot, &kai, "pause", &[], NOW + 1000)[0]).contains("Playing again"));
    let fwd = sub(&bot, &kai, "seek", &[("time", "+30")], NOW + 1000);
    assert!(
        fwd.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Seek(s), .. } if (89..=91).contains(s))),
        "{fwd:?}"
    );
    let back = sub(&bot, &kai, "seek", &[("time", "-1:00")], NOW + 1000);
    assert!(
        back.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Seek(s), .. } if (29..=31).contains(s))),
        "{back:?}"
    );
    // the merged parts are no longer shown in Discord's list but still work
    let music = gb_core::folds::menu().iter().find(|c| c.name == "music").unwrap();
    for gone in ["resume", "forward", "rewind", "voteskip"] {
        assert!(music.subs.iter().all(|s| s.name != gone), "{gone}");
    }
    let parts: std::collections::BTreeSet<&str> =
        music.subs.iter().map(|s| s.name.split(' ').next().unwrap()).collect();
    assert!(parts.len() <= 21, "{parts:?}");
}

#[test]
fn picking_a_saved_playlist_shows_its_songs_to_pick_from_or_play_all() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    for (i, s) in ["a", "b", "c"].iter().enumerate() {
        play(&bot, &kai, &format!("https://example.com/{s}.mp3"), NOW + i as i64);
    }
    let cmd = |sub: &str, args: &[(&str, &str)]| {
        let ev = CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: kai.clone(),
            name: "music".into(),
            sub: Some(sub.into()),
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: NOW + 10,
            from_form: true,
            ..Default::default()
        };
        bot.on_command(&ev, &|_| None, &mut |lo, _| lo)
    };
    assert!(said(&cmd("save", &[("name", "Chill")])[0]).contains("Saved **Chill** with 3 songs"));
    let press = |id: &str, values: &[&str]| {
        let ev = gb_core::ButtonEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: kai.clone(),
            id: id.into(),
            values: values.iter().map(|v| v.to_string()).collect(),
            at_ms: NOW + 20,
            ..Default::default()
        };
        bot.on_button(&ev, &|_| None, &mut |lo, _| lo)
    };
    let lists = cmd("playlists", &[]);
    let Action::Reply { card } = &lists[0] else { panic!("{lists:?}") };
    let pl = card.select.as_ref().unwrap().options[0].1.clone();
    // picking the playlist shows its songs (in place of the list), with play all and shuffle all
    let shown = press("mu:pl", &[&pl]);
    let Action::Update { card } = &shown[0] else { panic!("{shown:?}") };
    let labels: Vec<&str> = card.select.as_ref().unwrap().options.iter().map(|o| o.0.as_str()).collect();
    assert_eq!(labels.len(), 3, "{labels:?}");
    assert!(labels[0].starts_with("1. ") && card.select.as_ref().unwrap().max == 3);
    assert!(card.buttons.iter().any(|b| b.label.contains("Play all")));
    card.to_discord().unwrap();
    // two picked songs are queued
    bot.players.with(G, |p| p.queue.clear());
    let picked = press(&format!("mu:pls:{pl}"), &["0", "2"]);
    assert!(said(&picked[0]).contains("2"), "{picked:?}");
    bot.players.with(G, |p| assert_eq!(p.queue.len(), 2));
    bot.players.with(G, |p| p.queue.clear());
    press(&format!("mu:plall:{pl}"), &[]);
    bot.players.with(G, |p| assert_eq!(p.queue.len(), 3));
}

fn preloaded(actions: &[Action]) -> Option<Option<String>> {
    actions.iter().find_map(|a| match a {
        Action::Music { cmd: MusicCmd::Preload { track, .. }, .. } => Some(track.as_ref().map(|t| t.title.clone())),
        _ => None,
    })
}

fn later(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .find_map(|a| match a {
            Action::Music { cmd: MusicCmd::Preload { later, .. }, .. } => {
                Some(later.iter().map(|t| t.title.clone()).collect())
            }
            _ => None,
        })
        .unwrap_or_default()
}

#[test]
fn the_next_song_is_got_ready_while_one_plays_and_follows_the_queue_and_repeat() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    let out = play(&bot, &kai, "https://example.com/a.mp3", NOW);
    // nothing is got ready before the song has started
    assert_eq!(preloaded(&out), None);
    play(&bot, &kai, "https://example.com/b.mp3", NOW + 100);
    let a = uid_playing(&bot);
    // once it starts, the next song in the queue is got ready
    let out = bot.on_music(G, 0, Heard::Started(a.clone()), NOW + 1000);
    assert_eq!(preloaded(&out), Some(Some("b".into())), "{out:?}");
    // a song added after it is downloaded ahead too (smooth sound is on by default), with the same next song
    let out = play(&bot, &kai, "https://example.com/c.mp3", NOW + 2000);
    assert_eq!(preloaded(&out), Some(Some("b".into())), "{out:?}");
    assert_eq!(later(&out), vec!["c".to_string()]);
    // asked only once, not on every change to the card
    assert_eq!(preloaded(&press(&bot, &kai, "mu:up", NOW + 2500)), None);
    // shuffling or removing can change what's next; then the new next song is got ready instead
    bot.players.with(G, |p| p.queue.swap(0, 1));
    let out = press(&bot, &kai, "mu:up", NOW + 3000);
    assert_eq!(preloaded(&out), Some(Some("c".into())), "{out:?}");
    // repeat one: the same song again
    let out = music_cmd(&bot, &kai, "repeat", &[("mode", "one")], NOW + 4000);
    assert_eq!(preloaded(&out), Some(Some("a".into())), "{out:?}");
    // a play carries the server's sound settings
    bot.settings.set(G, "music", "eq", &json!("bass")).unwrap();
    bot.settings.set(G, "music", "crossfade", &json!(4)).unwrap();
    music_cmd(&bot, &kai, "repeat", &[("mode", "off")], NOW + 5000);
    let out = bot.on_music(G, 0, Heard::Ended(a), NOW + 6000);
    let sound = out.iter().find_map(|a| match a {
        Action::Music { cmd: MusicCmd::Play { sound, .. }, .. } => Some(sound.clone()),
        _ => None,
    });
    assert_eq!(sound, Some(gb_core::music::Sound { eq: "bass".into(), crossfade: 4, even: true }));
    // the last song: nothing to get ready, so what was got ready is forgotten
    let c = uid_playing(&bot);
    let out = bot.on_music(G, 0, Heard::Started(c), NOW + 7000);
    assert_eq!(preloaded(&out), Some(Some("b".into())), "{out:?}");
    bot.players.with(G, |p| p.queue.clear());
    let out = press(&bot, &kai, "mu:up", NOW + 8000);
    assert_eq!(preloaded(&out), Some(None), "{out:?}");
}

#[test]
fn shuffle_is_a_real_shuffle_that_stays_on_and_spreads_artists_out() {
    use gb_core::music::{spread_shuffle, Track};
    let song = |artist: &str, n: usize| Track {
        title: format!("{artist} {n}"),
        artist: Some(artist.into()),
        source: "link".into(),
        ..Default::default()
    };
    // 4 artists, 5 songs each, in order: a plain shuffle often puts the same artist side by side; a real one rarely does
    let list: Vec<Track> = ["A", "B", "C", "D"].iter().flat_map(|a| (0..5).map(move |n| song(a, n))).collect();
    let mut firsts = std::collections::HashSet::new();
    let mut side_by_side = 0;
    for _ in 0..200 {
        let mut l = list.clone();
        spread_shuffle(&mut l);
        assert_eq!(l.len(), 20);
        side_by_side += l.windows(2).filter(|w| w[0].artist == w[1].artist).count();
        firsts.insert(l[0].title.clone());
        // every song is still there once
        let mut names: Vec<_> = l.iter().map(|t| t.title.clone()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 20);
    }
    // a plain random order has about 4 artist repeats in 20 songs; spread out it's well under 1
    assert!(side_by_side < 200, "{side_by_side} repeats in 200 shuffles");
    // and it really is random: many different songs come first
    assert!(firsts.len() >= 15, "only {} different first songs", firsts.len());

    // the player's shuffle stays on: the queue is mixed and later songs go in at random places
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    bot.settings.set(G, "music", "maxPerMember", &json!(50)).unwrap();
    for k in 0..12 {
        play(&bot, &kai, &format!("https://example.com/{k}.mp3"), NOW + k);
    }
    let out = press(&bot, &kai, "mu:shuffle", NOW + 100);
    assert!(out.iter().any(|a| matches!(a, Action::FollowUp { .. }) && said(a).contains("Shuffle is on")), "{out:?}");
    assert!(bot.players.with(G, |p| p.shuffle));
    let mut last = 0;
    for k in 0..30 {
        play(&bot, &kai, &format!("https://example.com/late{k}.mp3"), NOW + 200 + k);
        let name = format!("late{k}");
        last += bot.players.with(G, |p| p.queue.last().is_some_and(|t| t.title == name) as usize);
    }
    assert!(last < 12, "new songs kept landing at the end ({last} of 30)");
    let out = press(&bot, &kai, "mu:shuffle", NOW + 300);
    assert!(out.iter().any(|a| matches!(a, Action::FollowUp { .. }) && said(a).contains("Shuffle is off")), "{out:?}");
}

#[test]
fn a_cover_found_while_getting_a_song_ready_shows_on_the_player() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    // a song with no cover yet (found by a search when its turn comes, say)
    play(&bot, &kai, "https://example.com/a.mp3", NOW);
    let uid = uid_playing(&bot);
    bot.players.with(G, |p| assert!(p.now.as_ref().unwrap().cover().is_none()));
    let out = bot.on_music(
        G,
        0,
        Heard::Found { uid: uid.clone(), page: Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ".into()), art: None },
        NOW + 500,
    );
    bot.players.with(G, |p| {
        assert_eq!(p.now.as_ref().unwrap().cover().as_deref(), Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"))
    });
    // the player card is updated with it (when there is one posted); news about another song changes nothing
    let _ = out;
    assert!(bot
        .on_music(
            G,
            0,
            Heard::Found { uid: "nope".into(), page: None, art: Some("https://i.ytimg.com/x.jpg".into()) },
            NOW + 600
        )
        .is_empty());
    // a cover from a site Discord can't be trusted with is not used
    play(&bot, &kai, "https://example.com/b.mp3", NOW + 700);
    let b = bot.players.with(G, |p| p.queue[0].uid.clone());
    bot.on_music(
        G,
        0,
        Heard::Found { uid: b, page: None, art: Some("https://tracker.example/x.png".into()) },
        NOW + 800,
    );
    bot.players.with(G, |p| assert!(p.queue[0].cover().is_none()));
}

#[test]
fn the_queue_on_the_player_pages_and_takes_songs_out() {
    let (_tmp, bot) = bot();
    let (kai, ana) = (member("1"), member("2"));
    bot.on_voice(G, &kai, Some(VC), true);
    bot.on_voice(G, &ana, Some(VC), true);
    bot.settings.set(G, "music", "maxPerMember", &json!(50)).unwrap();
    for k in 0..13 {
        play(&bot, &kai, &format!("https://example.com/k{k}.mp3"), NOW + k);
    }
    play(&bot, &ana, "https://example.com/ana.mp3", NOW + 100);
    let card = |a: &Action| match a {
        Action::Reply { card } | Action::Update { card } => card.clone(),
        _ => panic!("{a:?}"),
    };
    // Kai's queue: page 1 of 2, and Kai may take out only Kai's own songs (Ana is listening too)
    let out = press(&bot, &kai, "mu:queue", NOW + 200);
    let c = card(&out[0]);
    assert!(c.private);
    let text = c.to_discord().unwrap().to_string();
    assert!(text.contains("Page 1 of 2") && text.contains("13 songs") || text.contains("Page 1 of 2"), "{text}");
    let sel = c.select.clone().unwrap();
    assert_eq!(sel.id, "mu:qrm:0");
    assert_eq!(sel.options.len(), 10);
    // page 2 has Ana's song, which Kai can't pick
    let c = card(&press(&bot, &kai, "mu:qpg:1", NOW + 300)[0]);
    assert_eq!(c.select.as_ref().unwrap().options.len(), 2, "{:?}", c.select);
    // Kai takes two songs out
    let picks: Vec<String> = sel.options.iter().take(2).map(|o| o.1.clone()).collect();
    let ev = gb_core::ButtonEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: kai.clone(),
        id: "mu:qrm:0".into(),
        values: picks.clone(),
        at_ms: NOW + 400,
        ..Default::default()
    };
    let out = bot.on_button(&ev, &|_| None, &mut |lo, _| lo);
    assert!(card(&out[0]).to_discord().unwrap().to_string().contains("Took 2 songs out"), "{out:?}");
    bot.players.with(G, |p| {
        assert_eq!(p.queue.len(), 11);
        assert!(p.queue.iter().all(|t| !picks.contains(&t.uid)));
    });
    // Ana can't take Kai's songs out; "Take out my songs" takes out only hers
    let ana_song = bot.players.with(G, |p| p.queue.iter().find(|t| t.by == "2").unwrap().uid.clone());
    let kai_song = bot.players.with(G, |p| p.queue[0].uid.clone());
    let ev = gb_core::ButtonEvent { member: ana.clone(), values: vec![kai_song], ..ev.clone() };
    let out = bot.on_button(&ev, &|_| None, &mut |lo, _| lo);
    assert!(card(&out[0]).to_discord().unwrap().to_string().contains("only take out songs you added"), "{out:?}");
    let c = card(&press(&bot, &ana, "mu:queue", NOW + 500)[0]);
    assert!(c.buttons.iter().any(|b| b.label == "Take out my songs"));
    press(&bot, &ana, "mu:qclear", NOW + 600);
    bot.players.with(G, |p| {
        assert_eq!(p.queue.len(), 10);
        assert!(p.queue.iter().all(|t| t.uid != ana_song));
    });
    // a DJ (Manage Channels) can clear everyone's
    let dj = Member { perms: 1 << 4, ..member("3") };
    press(&bot, &dj, "mu:qclear", NOW + 700);
    bot.players.with(G, |p| assert!(p.queue.is_empty()));
}

#[test]
fn helper_music_bots_are_named_after_the_main_bot() {
    use gb_core::music::music_bot_name;
    assert_eq!(music_bot_name("Good Boy", 1, 1), "Good Boy Music");
    assert_eq!(music_bot_name("Good Boy", 1, 2), "Good Boy Music 1");
    assert_eq!(music_bot_name("Good Boy", 2, 2), "Good Boy Music 2");
    // a custom bot's own name is used
    assert_eq!(music_bot_name("Sir Barksalot", 3, 3), "Sir Barksalot Music 3");
    // Discord's 32-character limit
    let long = music_bot_name("The Very Long Name Of Somebody's Bot", 10, 12);
    assert!(long.chars().count() <= 32 && long.ends_with(" Music 10"), "{long}");
    assert_eq!(music_bot_name("  ", 1, 1), "Good Boy Music");
}

#[test]
fn members_make_their_own_playlists_in_discord_and_fill_them() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    let ana = member("2");
    bot.db.get().data_set(G, "music", "mediaLinks", &json!({ "on": true })).unwrap();
    bot.on_voice(G, &kai, Some(VC), true);
    let cmd = |who: &Member, sub: &str, args: &[(&str, &str)], at: i64| {
        let ev = CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            name: "music".into(),
            sub: Some(sub.into()),
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: at,
            from_form: true,
            ..Default::default()
        };
        bot.on_command(&ev, &|_| None, &mut |lo, _| lo)
    };
    let press = |who: &Member, id: &str, values: &[&str]| {
        let ev = gb_core::ButtonEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            id: id.into(),
            values: values.iter().map(|v| v.to_string()).collect(),
            at_ms: NOW + 50,
            ..Default::default()
        };
        bot.on_button(&ev, &|_| None, &mut |lo, _| lo)
    };
    let fill = |who: &Member, id: &str, values: &[(&str, &str)]| {
        let ev = gb_core::FormEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: who.clone(),
            id: id.into(),
            values: values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: NOW + 60,
            ..Default::default()
        };
        bot.on_form(&ev, &|_| None, &mut |lo, _| lo)
    };
    // no playlist yet: adding offers to make one
    assert!(said(&cmd(&kai, "playlist add", &[("song", "lofi")], NOW)[0]).contains("don't have a playlist yet"));
    let made = cmd(&kai, "playlist new", &[("name", "Road  trip")], NOW + 1);
    let Action::Reply { card } = &made[0] else { panic!("{made:?}") };
    assert!(card.lines[0].contains("Made **Road trip**"), "{card:?}");
    assert!(card.buttons.iter().any(|b| b.label.contains("Add a song")));
    let pl = card.buttons.iter().find(|b| b.id.starts_with("mu:pladdf:")).unwrap().id["mu:pladdf:".len()..].to_string();
    // a song by name is looked up, then lands in the playlist, not the queue
    let out = cmd(&kai, "playlist add", &[("song", "never gonna give you up")], NOW + 2);
    assert!(said(&out[0]).contains("for the playlist"), "{out:?}");
    assert!(out.iter().any(|a| matches!(a, Action::Music { cmd: MusicCmd::Resolve { .. }, .. })));
    let song = gb_core::music::Track {
        title: "Never Gonna Give You Up".into(),
        source: "youtube".into(),
        page: Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ".into()),
        ..Default::default()
    };
    let back = bot.on_music_found(G, 0, "1", Ok(vec![song.clone()]), NOW + 3);
    assert!(said(&back[0]).contains("Added") && said(&back[0]).contains("Road trip"), "{back:?}");
    bot.players.with(G, |p| assert!(p.queue.is_empty() && p.now.is_none()));
    // the next lookup goes to the queue as usual
    let back = bot.on_music_found(G, 0, "1", Ok(vec![song.clone()]), NOW + 4);
    assert!(!said(&back[0]).contains("Road trip"), "{back:?}");
    bot.players.with(G, |p| {
        if p.now.is_none() {
            p.now = Some(p.queue.remove(0));
        }
    });
    // the song that's playing, from the playlist's button: already there
    assert!(said(&press(&kai, &format!("mu:pladdnow:{pl}"), &[])[0]).contains("already in that playlist"));
    // a link straight to a file goes in at once, from the Add a song pop-up
    assert!(said(&fill(&kai, &format!("mu:pladd:{pl}"), &[("song", "https://example.com/b.mp3")])[0]).contains("Added"));
    let shown = press(&kai, "mu:pl", &[&pl]);
    let Action::Update { card } = &shown[0] else { panic!("{shown:?}") };
    assert_eq!(card.select.as_ref().unwrap().options.len(), 2);
    card.to_discord().unwrap();
    // someone else can play it but not change it
    let theirs = press(&ana, "mu:pl", &[&pl]);
    let Action::Update { card } = &theirs[0] else { panic!() };
    assert!(card.buttons.iter().all(|b| !b.label.contains("Delete")) && card.lines.join(" ").contains("Made by"));
    assert!(said(&press(&ana, &format!("mu:pldelok:{pl}"), &[])[0]).contains("Only the person who made"));
    // take a song out, rename, delete
    let rm = press(&kai, &format!("mu:plrm:{pl}"), &["0"]);
    let Action::Update { card } = &rm[0] else { panic!("{rm:?}") };
    assert!(card.lines[0].contains("Took out 1 song") && card.select.as_ref().unwrap().options.len() == 1);
    assert!(said(&fill(&kai, &format!("mu:plren:{pl}"), &[("name", "Drive")])[0]).contains("Renamed it to **Drive**"));
    assert!(
        matches!(&press(&kai, &format!("mu:pldel:{pl}"), &[])[0], Action::Update { card } if card.title.as_deref() == Some("Delete this playlist?"))
    );
    press(&kai, &format!("mu:pldelok:{pl}"), &[]);
    assert!(said(&cmd(&kai, "playlist list", &[], NOW + 70)[0]).contains("no playlists yet"));
}

#[test]
fn members_upload_their_own_songs_to_play_or_keep_in_a_playlist() {
    let (_tmp, bot) = bot();
    let kai = member("1");
    bot.on_voice(G, &kai, Some(VC), true);
    let up = "https://cdn.discordapp.com/ephemeral-attachments/1/2/My_Song.mp3?ex=1";
    let cmd = |sub: &str, args: &[(&str, &str)]| {
        let ev = CommandEvent {
            guild: G.into(),
            place: Place::channel(CH),
            member: kai.clone(),
            name: "music".into(),
            sub: Some(sub.into()),
            args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            at_ms: NOW,
            from_form: true,
            ..Default::default()
        };
        bot.on_command(&ev, &|_| None, &mut |lo, _| lo)
    };
    // an uploaded song plays like a link to a file
    let out = cmd("play", &[("file", up)]);
    assert_eq!(played(&out), Some((VC.to_string(), "My Song".to_string())), "{out:?}");
    // a file that isn't a song is refused
    assert!(said(&cmd("play", &[("file", "https://cdn.discordapp.com/ephemeral-attachments/1/2/a.png")])[0])
        .contains("isn't a song"));
    // the player's Add pop-up has an upload box, and an upload there plays too
    let form = gb_core::music::add_form_for_test(&bot, G);
    assert!(form.iter().any(|f| f.id == "file"), "{form:?}");
    // into a playlist: added, and kept somewhere lasting
    cmd("playlist new", &[("name", "Mine")]);
    let pl = bot.db.get().data_list(G, "music", "pl:", 5).unwrap()[0].1["id"].as_str().unwrap().to_string();
    let ev = gb_core::FormEvent {
        guild: G.into(),
        place: Place::channel(CH),
        member: kai.clone(),
        id: format!("mu:pladd:{pl}"),
        files: [("file".to_string(), vec![("My_Song.mp3".to_string(), up.to_string(), 4_000_000)])].into(),
        at_ms: NOW + 5,
        ..Default::default()
    };
    let out = bot.on_form(&ev, &|_| None, &mut |lo, _| lo);
    assert!(said(&out[0]).contains("Added") && said(&out[0]).contains("Mine"), "{out:?}");
    let Some(Action::HostPicture { note, user, .. }) = out.get(1) else { panic!("{out:?}") };
    assert_eq!(user, "1");
    let lasting = "https://cdn.discordapp.com/attachments/9/8/My_Song.mp3?ex=2";
    bot.on_picture(G, note, Ok(lasting.into()), NOW + 6);
    let saved = bot.db.get().data_get(G, "music", &format!("pl:{pl}")).unwrap().unwrap();
    assert_eq!(saved["tracks"][0]["url"], lasting);
    // too big, or uploads turned off
    let big = gb_core::FormEvent {
        files: [("file".to_string(), vec![("b.mp3".to_string(), up.to_string(), 40_000_000)])].into(),
        ..ev.clone()
    };
    assert!(said(&bot.on_form(&big, &|_| None, &mut |lo, _| lo)[0]).contains("too big"));
    bot.settings.set(G, "music", "allowUploads", &json!(false)).unwrap();
    assert!(said(&cmd("play", &[("file", up)])[0]).contains("turned off"));
}

#[test]
fn the_dashboard_gets_album_covers_even_for_songs_saved_without_one() {
    // live 4.4.x sent only the picture saved with a song, which old playlists and some YouTube songs never had
    let (_t, bot) = bot();
    let yt = |id: &str, art: serde_json::Value| json!({ "uid": id, "title": format!("Song {id}"), "source": "youtube", "page": format!("https://www.youtube.com/watch?v={id}"), "art": art });
    bot.db
        .get()
        .data_set(
            G,
            "music",
            "pl:old",
            &json!({ "id": "old", "name": "Old one", "by": "1", "byName": "Kai", "createdAt": 1, "updatedAt": 2,
                "tracks": [yt("aaaaaaaaaaa", serde_json::Value::Null), yt("bbbbbbbbbbb", json!("https://i.ytimg.com/vi/bbbbbbbbbbb/maxresdefault.jpg"))] }),
        )
        .unwrap();
    let (v, _) = bot.music_api(G, "view", "player", &json!({}), NOW).unwrap();
    let pl = v["playlists"].as_array().unwrap().iter().find(|p| p["id"] == "old").unwrap().clone();
    assert_eq!(
        pl["art"],
        json!(["https://i.ytimg.com/vi/aaaaaaaaaaa/hqdefault.jpg", "https://i.ytimg.com/vi/bbbbbbbbbbb/hqdefault.jpg"])
    );
    let (full, _) = bot.music_api(G, "view", "playlist", &json!({ "id": "old" }), NOW).unwrap();
    let arts: Vec<&str> = full["tracks"].as_array().unwrap().iter().filter_map(|t| t["art"].as_str()).collect();
    assert_eq!(arts.len(), 2, "{full}");
    assert!(arts.iter().all(|a| a.ends_with("/hqdefault.jpg")));
}
