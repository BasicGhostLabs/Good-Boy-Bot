//! Fun: the magic 8-ball, dice, shipping two members and conversation topics. One command, `/fun`.

use crate::bot::{CommandSpec, Opt, Sub, Takes};
use crate::card::bar_text;
use crate::store::Data;
use crate::{Action, Area, ButtonEvent, ButtonStyle, Card, CommandEvent, Db, Def};
use serde_json::json;

pub const MODULE: &str = "fun";
pub static SETTINGS: &[Def] = &[];
pub const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "fun",
    about: "8-ball, dice, ship, topics and party games",
    module: MODULE,
    options: &[],
    subs: &[
        Sub {
            name: "8ball",
            about: "Ask the magic 8-ball",
            options: &[Opt { name: "question", about: "A yes-or-no question", takes: Takes::Text, required: true }],
        },
        Sub {
            name: "dice",
            about: "Roll dice",
            options: &[
                Opt {
                    name: "count",
                    about: "How many (1-10)",
                    takes: Takes::Whole { min: 1, max: 10 },
                    required: false,
                },
                Opt {
                    name: "sides",
                    about: "Sides on each (2-1000, default 6)",
                    takes: Takes::Whole { min: 2, max: 1000 },
                    required: false,
                },
            ],
        },
        Sub {
            name: "ship",
            about: "How well two people match",
            options: &[
                Opt { name: "a", about: "Someone", takes: Takes::Member, required: true },
                Opt { name: "b", about: "Someone else (you if empty)", takes: Takes::Member, required: false },
            ],
        },
        Sub { name: "topic", about: "Something to talk about", options: &[] },
        Sub { name: "would-you-rather", about: "Two choices; everyone votes with the buttons", options: &[] },
        Sub {
            name: "truth-or-dare",
            about: "A truth or a dare, with buttons for the next one",
            options: &[Opt {
                name: "pick",
                about: "Truth, dare or random",
                takes: Takes::Choice(&[("Truth", "truth"), ("Dare", "dare"), ("Random", "random")]),
                required: false,
            }],
        },
        Sub { name: "never-have-i-ever", about: "Never have I ever; press I have or I never", options: &[] },
        Sub {
            name: "tic-tac-toe",
            about: "Play tic-tac-toe against someone or Good Boy",
            options: &[Opt {
                name: "opponent",
                about: "Who to play (Good Boy if empty)",
                takes: Takes::Member,
                required: false,
            }],
        },
        Sub {
            name: "connect-four",
            about: "Play Connect Four against someone or Good Boy",
            options: &[Opt {
                name: "opponent",
                about: "Who to play (Good Boy if empty)",
                takes: Takes::Member,
                required: false,
            }],
        },
        Sub { name: "daily-word", about: "Guess today's five-letter word in six tries", options: &[] },
    ],
}];

pub const EIGHT_BALL: &[&str] = &[
    "It is certain.",
    "Without a doubt.",
    "Yes, definitely.",
    "You may rely on it.",
    "As I see it, yes.",
    "Most likely.",
    "Outlook good.",
    "Yes.",
    "Signs point to yes.",
    "Reply hazy, try again.",
    "Ask again later.",
    "Better not tell you now.",
    "Cannot predict now.",
    "Concentrate and ask again.",
    "Don't count on it.",
    "My reply is no.",
    "My sources say no.",
    "Outlook not so good.",
    "Very doubtful.",
    "Woof. (That means no.)",
];
pub const TOPICS: &[&str] = &[
    "What is a skill you wish you had?",
    "What was the best thing that happened to you this week?",
    "If you could live in any fictional world, which would it be?",
    "What is your favorite comfort food?",
    "What game have you played the most hours of?",
    "What is a hobby you would like to try?",
    "If you had a pet dragon, what would you name it?",
    "What is the best movie you have seen this year?",
    "Mountains or beach?",
    "What song is stuck in your head right now?",
    "What is your go-to snack when gaming?",
    "If you could have any superpower, what would you pick?",
    "What is something small that always makes your day better?",
    "What was your favorite cartoon as a kid?",
    "Would you rather explore space or the deep ocean?",
    "What is the most useless talent you have?",
    "Cats, dogs, or something weirder?",
    "What would your perfect day look like?",
    "What is an underrated game everyone should try?",
    "If you could instantly learn a language, which one?",
    "What is the best gift you have ever received?",
    "Morning person or night owl?",
    "What is a food you could eat every day?",
    "If you could meet any historical figure, who would it be?",
    "What is your favorite season and why?",
    "What app do you use the most?",
    "What would you do with a free day and no responsibilities?",
    "What is the last thing that made you laugh out loud?",
    "Which emoji do you use the most?",
    "What is your dream holiday destination?",
];

pub const WOULD_YOU_RATHER: &[(&str, &str)] = &[
    ("be able to fly", "be invisible"),
    ("always be 10 minutes late", "always be 20 minutes early"),
    ("have unlimited pizza", "have unlimited tacos"),
    ("live without music", "live without games"),
    ("talk to animals", "speak every language"),
    ("explore space", "explore the deep ocean"),
    ("never use social media again", "never watch another movie"),
    ("have a pet dragon", "have a pet unicorn"),
    ("be the funniest person in the room", "be the smartest"),
    ("only whisper", "only shout"),
    ("have a rewind button", "have a pause button for life"),
    ("live in a treehouse", "live in a houseboat"),
    ("know every game's ending", "never be spoiled again but forget the endings"),
    ("fight one horse-sized duck", "fight a hundred duck-sized horses"),
    ("be a famous streamer", "be a famous musician"),
    ("have summer all year", "have winter all year"),
    ("give up your phone for a month", "give up sweets for a year"),
    ("always have to sing", "always have to dance"),
    ("teleport anywhere", "read minds"),
    ("eat only breakfast foods", "eat only dinner foods"),
    ("be stuck in a horror game", "be stuck in a racing game"),
    ("have no internet for a week", "have no hot water for a week"),
    ("be a wizard", "be a superhero"),
    ("have a personal chef", "have a personal driver"),
    ("never sleep", "never eat"),
    ("be able to breathe underwater", "be able to see in the dark"),
    ("live 100 years in the past", "live 100 years in the future"),
    ("find true love", "find a suitcase with a million dollars"),
    ("have a giant cat", "have a tiny elephant"),
    ("only play one game forever", "never replay any game"),
];
pub const TRUTHS: &[&str] = &[
    "What's the most embarrassing thing you've done online?",
    "What's a game you pretend to like but don't?",
    "Who in this server would you trust with a secret?",
    "What's the weirdest thing you've ever eaten?",
    "What's your most-used emoji and why?",
    "What's the longest you've gone without sleep?",
    "What's a guilty pleasure song?",
    "What's the silliest thing you've cried about?",
    "What was your first username?",
    "What's the last thing you searched for?",
    "What's a habit you want to break?",
    "What's the worst gift you've ever gotten?",
    "What's a hill you'll die on?",
    "What's your biggest pet peeve?",
    "Have you ever rage quit? What game?",
    "What's something you've never told anyone here?",
    "What's your worst cooking disaster?",
    "What's the most money you've spent on a game?",
    "Who was your first celebrity crush?",
    "What's the dumbest way you've been hurt?",
];
pub const DARES: &[&str] = &[
    "Send the 5th picture in your camera roll (keep it clean!).",
    "Talk in only emojis for the next 10 minutes.",
    "Change your nickname to something the next person picks for an hour.",
    "Write a short poem about the person above you.",
    "Send a voice message singing one line of any song.",
    "Use a terrible pickup line on the chat.",
    "Type your next 3 messages without vowels.",
    "Share your most-played song right now.",
    "Describe your day like a nature documentary.",
    "Compliment the last 3 people who talked.",
    "Send your best dad joke.",
    "Speak like a pirate until your next turn.",
    "Post your current screen's wallpaper.",
    "Do your best impression of a bot reply.",
    "Rate everyone's profile picture from 1 to 10.",
    "Tell the chat a fun fact nobody asked for.",
    "Write a review of your breakfast like a food critic.",
    "Make up a new holiday and explain how it's celebrated.",
    "Draw something in 60 seconds and post it.",
    "Let the chat pick your profile picture for a day.",
];
pub const NEVER: &[&str] = &[
    "Never have I ever stayed up all night gaming.",
    "Never have I ever fallen asleep on a call.",
    "Never have I ever sent a message to the wrong person.",
    "Never have I ever broken a bone.",
    "Never have I ever been on TV.",
    "Never have I ever pretended to be sick to skip something.",
    "Never have I ever eaten a whole pizza alone.",
    "Never have I ever cheated in a game.",
    "Never have I ever laughed so hard I cried.",
    "Never have I ever forgotten a friend's birthday.",
    "Never have I ever cut my own hair.",
    "Never have I ever gone a whole day without my phone.",
    "Never have I ever been to another continent.",
    "Never have I ever cried during a movie.",
    "Never have I ever lost my keys twice in one day.",
    "Never have I ever sung karaoke.",
    "Never have I ever broken a controller.",
    "Never have I ever spent a whole weekend in bed.",
    "Never have I ever gotten lost in my own town.",
    "Never have I ever stayed in a game lobby for an hour.",
];
fn pick(len: usize, roll: &mut dyn FnMut(i64, i64) -> i64) -> usize {
    roll(0, len as i64 - 1).clamp(0, len as i64 - 1) as usize
}
fn wyr_card(i: usize, token: &str, votes: (usize, usize)) -> Card {
    let (a, b) = WOULD_YOU_RATHER[i % WOULD_YOU_RATHER.len()];
    let total = (votes.0 + votes.1).max(1);
    Card::new(Area::Games)
        .title("🤔 Would you rather...")
        .line(format!(
            "🅰️ **{a}**\n{} {}%\n\n🅱️ **{b}**\n{} {}%",
            bar_text(votes.0 as i64, total as i64, 12),
            votes.0 * 100 / total,
            bar_text(votes.1 as i64, total as i64, 12),
            votes.1 * 100 / total
        ))
        .line(format!("-# {} vote{}", votes.0 + votes.1, if votes.0 + votes.1 == 1 { "" } else { "s" }))
        .button(format!("fun:wyr:{token}:{i}:a"), "A", ButtonStyle::Primary)
        .button(format!("fun:wyr:{token}:{i}:b"), "B", ButtonStyle::Primary)
        .button("fun:wyrnew", "Another", ButtonStyle::Plain)
}
fn tod_card(kind: &str, roll: &mut dyn FnMut(i64, i64) -> i64, who: &str) -> Card {
    let kind = if kind == "random" {
        if roll(0, 1) == 0 {
            "truth"
        } else {
            "dare"
        }
    } else {
        kind
    };
    let (title, text) = if kind == "dare" {
        ("🔥 Dare", DARES[pick(DARES.len(), roll)])
    } else {
        ("🙊 Truth", TRUTHS[pick(TRUTHS.len(), roll)])
    };
    Card::new(Area::Games)
        .title(title)
        .line(format!("{text}\n-# For <@{who}>"))
        .button("fun:tod:truth", "Truth", ButtonStyle::Good)
        .button("fun:tod:dare", "Dare", ButtonStyle::Danger)
        .button("fun:tod:random", "Random", ButtonStyle::Plain)
}
fn nhie_card(i: usize, token: &str, have: usize, never: usize) -> Card {
    Card::new(Area::Games)
        .title("🙋 Never have I ever")
        .line(format!("**{}**\n\n🙋 I have: **{have}** · 🙅 I never: **{never}**", NEVER[i % NEVER.len()]))
        .button(format!("fun:nhie:{token}:{i}:have"), "I have", ButtonStyle::Good)
        .button(format!("fun:nhie:{token}:{i}:never"), "I never", ButtonStyle::Danger)
        .button("fun:nhienew", "Next", ButtonStyle::Plain)
}
/// The party game buttons: votes on a would-you-rather or never-have-I-ever card, and "another one".
pub fn button(db: &Db, ev: &ButtonEvent, rest: &str, roll: &mut dyn FnMut(i64, i64) -> i64) -> Vec<Action> {
    let token = format!("{:x}", ev.at_ms);
    let parts: Vec<&str> = rest.split(':').collect();
    match parts.as_slice() {
        ["wyrnew"] => vec![Action::Send {
            channel: ev.place.channel.clone(),
            card: wyr_card(pick(WOULD_YOU_RATHER.len(), roll), &token, (0, 0)),
            ping: Vec::new(),
            roles: Vec::new(),
        }],
        ["nhienew"] => vec![Action::Send {
            channel: ev.place.channel.clone(),
            card: nhie_card(pick(NEVER.len(), roll), &token, 0, 0),
            ping: Vec::new(),
            roles: Vec::new(),
        }],
        ["bg", tok, cell] => crate::boardgames::press(db, ev, tok, cell),
        ["dw", "guess"] => vec![crate::dailyword::form()],
        ["dw", "play"] => vec![Action::Reply { card: crate::dailyword::board(db, &ev.guild, &ev.member.id, ev.at_ms) }],
        ["dw", "share"] => match crate::dailyword::share(db, &ev.guild, &ev.member.id, ev.at_ms) {
            Some(card) => vec![
                Action::Send { channel: ev.place.channel.clone(), card, ping: Vec::new(), roles: Vec::new() },
                Action::Reply { card: Card::new(Area::Games).line("Shared!").private() },
            ],
            None => vec![Action::Reply { card: Card::new(Area::Games).line("Finish today's word first.").private() }],
        },
        ["tod", kind] => vec![Action::Send {
            channel: ev.place.channel.clone(),
            card: tod_card(kind, roll, &ev.member.id),
            ping: Vec::new(),
            roles: Vec::new(),
        }],
        [game @ ("wyr" | "nhie"), tok, i, side] => {
            let d = Data { db, guild: &ev.guild, module: MODULE };
            let key = format!("votes:{tok}");
            let mut v = d.get(&key).unwrap_or_else(|| json!({}));
            let obj = v.as_object_mut().expect("votes are an object");
            // one vote each: pressing the other side moves it, pressing the same side again takes it back
            let had = obj.get(&ev.member.id).and_then(|x| x.as_str()).map(str::to_string);
            if had.as_deref() == Some(*side) {
                obj.remove(&ev.member.id);
            } else {
                obj.insert(ev.member.id.clone(), json!(side));
            }
            let count = |s: &str| obj.values().filter(|x| x.as_str() == Some(s)).count();
            let i = i.parse::<usize>().unwrap_or(0);
            let card = if *game == "wyr" {
                wyr_card(i, tok, (count("a"), count("b")))
            } else {
                nhie_card(i, tok, count("have"), count("never"))
            };
            d.set(&key, &v);
            vec![Action::Update { card }]
        }
        _ => {
            vec![Action::Reply { card: Card::new(Area::Games).line("That button is from an older message.").private() }]
        }
    }
}

/// A match percentage that is always the same for the same two people (the same sum as Good Boy 3).
pub fn ship_percent(a: &str, b: &str) -> u32 {
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    let mut h: u32 = 2166136261;
    for unit in format!("{x}:{y}").encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(16777619);
    }
    h % 101
}
/// The first half of one name and the second half of the other.
pub fn ship_name(a: &str, b: &str) -> String {
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    let joined: Vec<u16> = a[..a.len().div_ceil(2)].iter().chain(&b[b.len() / 2..]).copied().collect();
    String::from_utf16_lossy(&joined)
}
pub fn ship_verdict(p: u32) -> &'static str {
    match p {
        90.. => "A perfect match! 💞",
        70.. => "Made for each other 💕",
        50.. => "There's something there 💗",
        30.. => "Could be friends first 🤝",
        10.. => "Not looking great 😬",
        _ => "Never going to happen 💔",
    }
}
fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max.saturating_sub(1)).collect::<String>())
    }
}

pub fn command(db: &Db, ev: &CommandEvent, roll: &mut dyn FnMut(i64, i64) -> i64) -> Action {
    let card = match ev.sub.as_deref() {
        Some("8ball") => {
            let q = ev.args.get("question").map(String::as_str).unwrap_or("");
            Card::new(Area::Games)
                .title("🎱 Magic 8-ball")
                .line(format!("**You asked**\n{}", short(q, 1000)))
                .line(format!("**The 8-ball says**\n**{}**", EIGHT_BALL[roll(0, EIGHT_BALL.len() as i64 - 1) as usize]))
        }
        Some("dice") => {
            let num = |k: &str, d: i64, lo: i64, hi: i64| {
                ev.args.get(k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(d).clamp(lo, hi)
            };
            let (count, sides) = (num("count", 1, 1, 10), num("sides", 6, 2, 1000));
            let rolls: Vec<i64> = (0..count).map(|_| roll(1, sides)).collect();
            let total: i64 = rolls.iter().sum();
            let shown = rolls.iter().map(|r| format!("**{r}**")).collect::<Vec<_>>().join(" + ");
            Card::new(Area::Games).line(format!(
                "🎲 {count}d{sides}: {shown}{}",
                if count > 1 { format!(" = **{total}**") } else { String::new() }
            ))
        }
        Some("ship") => {
            let Some(a) = ev.target.as_ref() else {
                return Action::Reply { card: Card::new(Area::Games).line("Pick someone to ship.").private() };
            };
            let b = ev.target2.as_ref().unwrap_or(&ev.member);
            let p = if a.id == b.id { 100 } else { ship_percent(&a.id, &b.id) };
            Card::new(Area::Games).title(format!("💘 {} × {}", short(&a.name, 40), short(&b.name, 40))).line(format!(
                "Ship name: **{}**\n{} **{p}%**\n{}",
                short(&ship_name(&a.name, &b.name), 60),
                bar_text(p as i64, 100, 14),
                if a.id == b.id { "Self-love is important 💖" } else { ship_verdict(p) }
            ))
        }
        Some("tic-tac-toe") => crate::boardgames::start(db, &ev.guild, "ttt", &ev.member, ev.target.as_ref(), ev.at_ms),
        Some("connect-four") => crate::boardgames::start(db, &ev.guild, "c4", &ev.member, ev.target.as_ref(), ev.at_ms),
        Some("daily-word") => crate::dailyword::board(db, &ev.guild, &ev.member.id, ev.at_ms),
        Some("would-you-rather") => wyr_card(pick(WOULD_YOU_RATHER.len(), roll), &format!("{:x}", ev.at_ms), (0, 0)),
        Some("truth-or-dare") => tod_card(
            ev.args
                .get("pick")
                .map(String::as_str)
                .filter(|k| ["truth", "dare", "random"].contains(k))
                .unwrap_or("random"),
            roll,
            &ev.member.id,
        ),
        Some("never-have-i-ever") => nhie_card(pick(NEVER.len(), roll), &format!("{:x}", ev.at_ms), 0, 0),
        _ => {
            Card::new(Area::Games).line(format!("💬 **Topic:** {}", TOPICS[roll(0, TOPICS.len() as i64 - 1) as usize]))
        }
    };
    Action::Reply { card }
}
