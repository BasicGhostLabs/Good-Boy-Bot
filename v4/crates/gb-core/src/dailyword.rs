//! The daily word: one five-letter word a day (the same for everyone, new at midnight UTC), six guesses,
//! 🟩 right spot, 🟨 in the word, ⬛ not in it. Guesses are saved per member per day (`dw:<day>:<user>`),
//! streaks in `dwstreak:<user>`. Buttons: `fun:dw:guess` (opens the form), `fun:dw:share`.

use crate::store::Data;
use crate::{Action, Area, ButtonStyle, Card, Db, Field};
use serde_json::{json, Value};

const MODULE: &str = crate::fun::MODULE;
const TRIES: usize = 6;
const DAY_MS: i64 = 86_400_000;

pub const WORDS: &[&str] = &[
    "apple", "beach", "brave", "bread", "brick", "cabin", "candy", "chair", "charm", "chess", "cloud", "coral",
    "crane", "crown", "dance", "dream", "eagle", "earth", "fairy", "feast", "field", "flame", "flute", "frost",
    "fruit", "ghost", "giant", "glove", "grape", "grass", "heart", "honey", "horse", "house", "jelly", "jolly",
    "kneel", "knife", "laser", "lemon", "light", "lucky", "magic", "mango", "maple", "melon", "money", "moose",
    "mouse", "music", "night", "ocean", "olive", "otter", "panda", "party", "peach", "pearl", "piano", "pilot",
    "pizza", "plant", "plaza", "power", "puppy", "queen", "quest", "quiet", "radio", "raven", "river", "robot",
    "royal", "salad", "scarf", "shark", "sheep", "shell", "shine", "skate", "smile", "snack", "snake", "space",
    "spark", "spice", "spoon", "storm", "sugar", "sunny", "sword", "table", "tiger", "toast", "torch", "tower",
    "train", "treat", "tulip", "unity", "vivid", "voice", "waltz", "water", "whale", "wheel", "witch", "world",
    "yacht", "young", "zebra", "badge", "bacon", "blaze", "bloom", "blush", "board", "bonus", "brush", "camel",
    "chalk", "cheer", "chill", "cider", "clock", "comet", "cozy", "daisy", "delta", "diner", "drift", "ember", "fable",
    "flock", "focus", "forge", "globe", "gravy", "guide", "hatch", "hobby", "igloo", "jewel", "karma", "koala",
    "latte", "lodge", "lunar", "mocha", "noble", "novel", "orbit", "paint", "pasta", "petal", "pixel", "quilt",
    "ranch", "relay", "rider", "saint", "scout", "solar", "sprout", "stamp", "swirl", "tempo", "thump", "trail",
    "tryst", "ultra", "vapor", "video", "wagon", "woven", "yeast",
];

/// Today's word (the list skips any entry that isn't five letters).
pub fn word_for(day: i64) -> &'static str {
    let five: Vec<&str> = WORDS.iter().copied().filter(|w| w.len() == 5).collect();
    // spread the days over the list so neighbors aren't alphabetical
    five[((day.rem_euclid(five.len() as i64)) * 37 % five.len() as i64) as usize]
}
/// 🟩🟨⬛ for one guess, counting repeated letters the usual way.
pub fn score(guess: &str, answer: &str) -> String {
    let g: Vec<char> = guess.chars().collect();
    let a: Vec<char> = answer.chars().collect();
    let mut out = vec!['⬛'; 5];
    let mut left: Vec<Option<char>> = a.iter().map(|c| Some(*c)).collect();
    for i in 0..5 {
        if g[i] == a[i] {
            out[i] = '🟩';
            left[i] = None;
        }
    }
    for i in 0..5 {
        if out[i] == '🟩' {
            continue;
        }
        if let Some(j) = left.iter().position(|c| *c == Some(g[i])) {
            out[i] = '🟨';
            left[j] = None;
        }
    }
    out.into_iter().collect()
}

fn day_of(now: i64) -> i64 {
    now.div_euclid(DAY_MS)
}
fn guesses(d: &Data, day: i64, user: &str) -> Vec<String> {
    d.get(&format!("dw:{day}:{user}"))
        .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
        .unwrap_or_default()
}
fn letters(g: &str) -> String {
    g.chars().map(|c| c.to_ascii_uppercase().to_string()).collect::<Vec<_>>().join(" ")
}

/// Your board for today (private).
pub fn board(db: &Db, guild: &str, user: &str, now: i64) -> Card {
    let d = Data { db, guild, module: MODULE };
    let day = day_of(now);
    let answer = word_for(day);
    let list = guesses(&d, day, user);
    let solved = list.last().is_some_and(|g| g == answer);
    let over = solved || list.len() >= TRIES;
    let mut lines: Vec<String> = list.iter().map(|g| format!("{} `{}`", score(g, answer), letters(g))).collect();
    for _ in list.len()..TRIES {
        lines.push("⬜⬜⬜⬜⬜".into());
    }
    let streak = d.get(&format!("dwstreak:{user}")).unwrap_or_else(|| json!({}));
    let foot = match (solved, over) {
        (true, _) => format!(
            "🎉 Solved in **{}/{TRIES}**! Streak: **{}**. A new word comes at midnight UTC.",
            list.len(),
            streak["n"].as_i64().unwrap_or(1)
        ),
        (false, true) => format!("The word was **{}**. A new one comes at midnight UTC.", answer.to_uppercase()),
        _ => format!(
            "Guess the five-letter word. {} guess{} left.",
            TRIES - list.len(),
            if TRIES - list.len() == 1 { "" } else { "es" }
        ),
    };
    let mut c = Card::new(Area::Games).title("🔤 Daily word").line(lines.join("\n")).line(foot).private();
    if !over {
        c = c.button("fun:dw:guess", "Guess", ButtonStyle::Good);
    }
    if !list.is_empty() && over {
        c = c.button("fun:dw:share", "Share my result", ButtonStyle::Primary);
    }
    c
}
pub fn form() -> Action {
    Action::Form {
        id: "fun:dw".into(),
        title: "Daily word".into(),
        fields: vec![Field {
            id: "word".into(),
            label: "Your guess (5 letters)".into(),
            required: true,
            max: 5,
            ..Default::default()
        }],
    }
}
/// A guess from the form.
pub fn guess(db: &Db, guild: &str, user: &str, word: &str, now: i64) -> Card {
    let d = Data { db, guild, module: MODULE };
    let day = day_of(now);
    let answer = word_for(day);
    let w = word.trim().to_lowercase();
    if w.chars().count() != 5 || !w.chars().all(|c| c.is_ascii_alphabetic()) {
        return Card::new(Area::Games).line("Your guess must be exactly 5 letters.").private();
    }
    let mut list = guesses(&d, day, user);
    if list.last().is_some_and(|g| g == answer) || list.len() >= TRIES {
        return board(db, guild, user, now);
    }
    list.push(w.clone());
    d.set(&format!("dw:{day}:{user}"), &json!(list));
    if w == answer {
        let st = d.get(&format!("dwstreak:{user}")).unwrap_or_else(|| json!({}));
        let n = if st["day"].as_i64() == Some(day - 1) { st["n"].as_i64().unwrap_or(0) + 1 } else { 1 };
        d.set(
            &format!("dwstreak:{user}"),
            &json!({ "day": day, "n": n, "best": st["best"].as_i64().unwrap_or(0).max(n) }),
        );
    }
    board(db, guild, user, now)
}
/// The share card: squares only, no letters, so nobody is spoiled.
pub fn share(db: &Db, guild: &str, user: &str, now: i64) -> Option<Card> {
    let d = Data { db, guild, module: MODULE };
    let day = day_of(now);
    let answer = word_for(day);
    let list = guesses(&d, day, user);
    let solved = list.last().is_some_and(|g| g == answer);
    if !(solved || list.len() >= TRIES) {
        return None;
    }
    let squares: Vec<String> = list.iter().map(|g| score(g, answer)).collect();
    let streak: Value = d.get(&format!("dwstreak:{user}")).unwrap_or_else(|| json!({}));
    Some(
        Card::new(Area::Games)
            .line(format!(
                "🔤 <@{user}> · Daily word #{} · **{}/{TRIES}**{}\n{}",
                day - 20_000,
                if solved { list.len().to_string() } else { "X".into() },
                if solved { format!(" · 🔥 {}", streak["n"].as_i64().unwrap_or(1)) } else { String::new() },
                squares.join("\n")
            ))
            .button("fun:dw:play", "Play today's word", ButtonStyle::Good),
    )
}
