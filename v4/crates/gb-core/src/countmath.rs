//! Math mode for counting channels. When a counting channel is busy (several people counting within a couple of
//! minutes), a round can start at random: for two minutes counting pauses and the bot asks math problems instead.
//! The first right answer to each one earns double XP, more for harder ones (science problems are worth the most).
//! Wrong answers only get a ❌: they never break the count, which carries on from where it was once the round ends.

use crate::store::Data;
use crate::{Action, Area, Card, Db, MessageEvent, Settings};
use serde_json::json;

/// How long a round lasts.
pub const ROUND_MS: i64 = 2 * 60_000;
/// How far back "busy" looks, and how busy is busy: right numbers and different people in that time.
const BUSY_MS: i64 = 2 * 60_000;
const BUSY_COUNTS: usize = 8;
const BUSY_PEOPLE: usize = 3;
/// The chance (out of 100) that a right number in a busy channel starts a round.
const START_CHANCE: i64 = 10;

/// One math problem: what is asked, its answer, how hard it is (1 to 5) and the XP it is worth (before doubling).
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub text: String,
    pub answer: f64,
    pub level: u8,
    pub xp: i64,
}
const LEVEL_NAMES: [&str; 5] = ["Quick math", "Order of operations", "Powers and roots", "Algebra", "Science"];
const LEVEL_XP: [i64; 5] = [10, 15, 20, 30, 45];
const ELEMENTS: &[(&str, i64)] = &[
    ("hydrogen", 1),
    ("helium", 2),
    ("lithium", 3),
    ("carbon", 6),
    ("nitrogen", 7),
    ("oxygen", 8),
    ("neon", 10),
    ("sodium", 11),
    ("magnesium", 12),
    ("aluminum", 13),
    ("silicon", 14),
    ("sulfur", 16),
    ("chlorine", 17),
    ("potassium", 19),
    ("calcium", 20),
    ("iron", 26),
    ("copper", 29),
    ("zinc", 30),
    ("silver", 47),
    ("gold", 79),
];

/// A problem of this level (1 to 5). Every answer is a whole number, so nobody has to guess how to round.
pub fn problem(level: u8, roll: &mut dyn FnMut(i64, i64) -> i64) -> Problem {
    let level = level.clamp(1, 5);
    let (text, answer) = match level {
        1 => match roll(0, 2) {
            0 => {
                let (a, b) = (roll(12, 99), roll(12, 99));
                (format!("{a} + {b}"), a + b)
            }
            1 => {
                let (a, b) = (roll(40, 150), roll(11, 39));
                (format!("{a} − {b}"), a - b)
            }
            _ => {
                let (a, b) = (roll(3, 12), roll(3, 12));
                (format!("{a} × {b}"), a * b)
            }
        },
        2 => {
            let (a, b, c) = (roll(2, 20), roll(2, 9), roll(2, 9));
            match roll(0, 2) {
                0 => (format!("{a} + {b} × {c}"), a + b * c),
                1 => (format!("({a} + {b}) × {c}"), (a + b) * c),
                _ => (format!("{b} × {c} − {a}"), b * c - a),
            }
        }
        3 => match roll(0, 3) {
            0 => {
                let a = roll(11, 25);
                (format!("{a}²"), a * a)
            }
            1 => {
                let k = roll(6, 25);
                (format!("√{}", k * k), k)
            }
            2 => {
                let k = roll(5, 12);
                (format!("2^{k}"), 1 << k)
            }
            _ => {
                let a = roll(3, 9);
                (format!("{a}³"), a * a * a)
            }
        },
        4 => {
            let mut x = roll(-12, 12);
            if x == 0 {
                x = 7;
            }
            match roll(0, 2) {
                0 | 1 => {
                    let (a, b) = (roll(2, 9), roll(-20, 20));
                    let c = a * x + b;
                    let side = match b {
                        0 => format!("{a}x"),
                        b if b > 0 => format!("{a}x + {b}"),
                        b => format!("{a}x − {}", -b),
                    };
                    (format!("Solve for x: {side} = {c}"), x)
                }
                _ => {
                    let x = x.abs() + 1;
                    (format!("Solve for x (x is positive): x² = {}", x * x), x)
                }
            }
        }
        _ => science(roll),
    };
    Problem { text, answer: answer as f64, level, xp: LEVEL_XP[usize::from(level) - 1] }
}
fn science(roll: &mut dyn FnMut(i64, i64) -> i64) -> (String, i64) {
    match roll(0, 7) {
        0 => {
            let (v, t) = (roll(4, 12) * 10, roll(2, 5));
            (format!("A train goes {v} km/h for {t} hours. How many kilometers does it travel?"), v * t)
        }
        1 => {
            let (m, a) = (roll(2, 25), roll(2, 9));
            (format!("F = m × a. A {m} kg box speeds up at {a} m/s². What is the force, in newtons?"), m * a)
        }
        2 => {
            let (i, r) = (roll(2, 9), roll(3, 30));
            (
                format!("V = I × R. A current of {i} A flows through a {r} Ω resistor. What is the voltage, in volts?"),
                i * r,
            )
        }
        3 => {
            let (f, l) = (roll(2, 20), roll(2, 15));
            (format!("A wave has a frequency of {f} Hz and a wavelength of {l} m. What is its speed, in m/s?"), f * l)
        }
        4 => {
            let (d, v) = (roll(2, 11), roll(3, 20));
            (
                format!(
                    "Density = mass ÷ volume. A block of {} g takes up {v} cm³. What is its density, in g/cm³?",
                    d * v
                ),
                d,
            )
        }
        5 => {
            let (name, protons) =
                ELEMENTS[roll(0, ELEMENTS.len() as i64 - 1).clamp(0, ELEMENTS.len() as i64 - 1) as usize];
            (format!("How many protons does an atom of {name} have?"), protons)
        }
        6 => {
            let (m, v) = (roll(1, 6) * 2, roll(2, 10));
            (
                format!(
                    "Kinetic energy = ½ × m × v². A {m} kg ball moves at {v} m/s. How much energy does it have, in joules?"
                ),
                m * v * v / 2,
            )
        }
        _ => {
            let k = roll(2, 12);
            (format!("Water weighs 18 g per mole. How many moles are in {} g of water?", 18 * k), k)
        }
    }
}

/// The number in an answer ("42", "x = 7", "-3", "1,000"), if there is one.
pub fn read_answer(text: &str) -> Option<f64> {
    let t = text.trim().to_lowercase();
    let t = t.strip_prefix("x").map(str::trim_start).and_then(|r| r.strip_prefix('=')).unwrap_or(&t).trim();
    let first: String = t.split_whitespace().next()?.chars().filter(|c| *c != ',').collect();
    let first = first.replace('−', "-");
    let n: f64 = first.parse().ok()?;
    n.is_finite().then_some(n)
}

/// A math round is going on in this channel.
pub fn running(db: &Db, guild: &str, ch: &str) -> bool {
    Data { db, guild, module: crate::counting::MODULE }.get(&key(ch)).is_some()
}
fn key(ch: &str) -> String {
    format!("math:{ch}")
}
fn post(channel: &str, card: Card) -> Action {
    Action::Send { channel: channel.to_string(), card, ping: Vec::new(), roles: Vec::new() }
}
fn ask_card(p: &Problem, xp_on: bool, first: Option<&str>) -> Card {
    let mut card = Card::new(Area::Games).title(format!("🧮 {}", LEVEL_NAMES[usize::from(p.level) - 1]));
    if let Some(intro) = first {
        card = card.line(intro.to_string());
    }
    card = card.line(format!("**{}**", p.text));
    if xp_on {
        card = card.line(format!("-# Worth **{} XP** (double XP). The first right answer wins it.", p.xp * 2));
    } else {
        card = card.line("-# The first right answer wins.".to_string());
    }
    card
}

/// A right number was counted: it is noted, and a round may start (only in a busy channel, at random, and not
/// sooner than the server allows after the last one).
pub fn after_count(
    db: &Db,
    settings: &Settings,
    ev: &MessageEvent,
    n: i64,
    xp_on: bool,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Vec<Action> {
    let d = Data { db, guild: &ev.guild, module: crate::counting::MODULE };
    let ch = ev.place.channel.as_str();
    let now = ev.at_ms;
    let mut busy: Vec<(String, i64)> =
        d.get(&format!("busy:{ch}")).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    busy.retain(|(_, at)| now - at < BUSY_MS);
    busy.push((ev.author.id.clone(), now));
    if busy.len() > 50 {
        busy.drain(..busy.len() - 50);
    }
    d.set(&format!("busy:{ch}"), &json!(busy));
    if !settings.bool(&ev.guild, crate::counting::MODULE, "mathMode") || d.get(&key(ch)).is_some() {
        return Vec::new();
    }
    let gap = settings.int(&ev.guild, crate::counting::MODULE, "mathEveryMinutes").max(1) * 60_000;
    if d.get(&format!("mathlast:{ch}")).and_then(|v| v.as_i64()).is_some_and(|last| now - last < gap) {
        return Vec::new();
    }
    let mut people: Vec<&str> = busy.iter().map(|(u, _)| u.as_str()).collect();
    people.sort_unstable();
    people.dedup();
    if busy.len() < BUSY_COUNTS || people.len() < BUSY_PEOPLE || roll(1, 100) > START_CHANCE {
        return Vec::new();
    }
    let p = problem(1, roll);
    d.set(
        &key(ch),
        &json!({ "until": now + ROUND_MS, "text": p.text, "answer": p.answer, "level": p.level, "xp": p.xp,
                 "solved": 0, "scores": {}, "count": n }),
    );
    vec![
        post(
            ch,
            ask_card(
                &p,
                xp_on,
                Some(&format!(
                    "**Math mode!** For the next 2 minutes, counting pauses and I ask math problems{}. Wrong answers don't break the count. Harder problems are worth more.",
                    if xp_on { " for **double XP**" } else { "" }
                )),
            ),
        ),
        Action::Later { after_ms: ROUND_MS as u64, note: format!("countmath:{ch}") },
    ]
}

/// The round in this channel, if one is going and it is over: it ends with who solved the most.
pub fn end_if_over(db: &Db, guild: &str, ch: &str, now: i64) -> Vec<Action> {
    let d = Data { db, guild, module: crate::counting::MODULE };
    let Some(st) = d.get(&key(ch)) else { return Vec::new() };
    if now < st["until"].as_i64().unwrap_or(0) {
        return Vec::new();
    }
    d.delete(&key(ch));
    d.set(&format!("mathlast:{ch}"), &json!(now));
    // after the break anyone may count the next number, even whoever counted last before it
    if let Some(mut count) = d.get(&format!("count:{ch}")) {
        count["last"] = serde_json::Value::Null;
        d.set(&format!("count:{ch}"), &count);
    }
    let mut scores: Vec<(String, i64)> = st["scores"]
        .as_object()
        .map(|m| m.iter().map(|(u, v)| (u.clone(), v.as_i64().unwrap_or(0))).collect())
        .unwrap_or_default();
    scores.sort_by_key(|s| std::cmp::Reverse(s.1));
    let solved = st["solved"].as_i64().unwrap_or(0);
    let next = st["count"].as_i64().unwrap_or(0) + 1;
    let mut card = Card::new(Area::Games).title("🧮 Math mode is over");
    if scores.is_empty() {
        card = card.line(format!("Nobody solved **{}** this time.", st["text"].as_str().unwrap_or("it")));
    } else {
        card = card.line(format!("**{solved}** problem{} solved.", if solved == 1 { "" } else { "s" }));
        let rows: Vec<String> =
            scores.iter().take(5).enumerate().map(|(i, (u, xp))| format!("{}. <@{u}> · {xp} XP", i + 1)).collect();
        card = card.line(rows.join("\n"));
    }
    vec![post(ch, card.line(format!("Counting carries on: the next number is **{next}**.")))]
}

/// A message while a round is going: an answer (right or wrong) or chatter. None when no round is going here.
pub fn during(
    db: &Db,
    settings: &Settings,
    ev: &MessageEvent,
    xp_on: bool,
    roll: &mut dyn FnMut(i64, i64) -> i64,
) -> Option<Vec<Action>> {
    let d = Data { db, guild: &ev.guild, module: crate::counting::MODULE };
    let ch = ev.place.channel.as_str();
    let mut st = d.get(&key(ch))?;
    let react = |emoji: &str| Action::React { channel: ch.to_string(), message: ev.id.clone(), emoji: emoji.into() };
    let Some(said) = read_answer(&ev.text) else { return Some(Vec::new()) };
    let answer = st["answer"].as_f64().unwrap_or(f64::NAN);
    if (said - answer).abs() > 1e-6 {
        return Some(vec![react("❌")]);
    }
    let xp = st["xp"].as_i64().unwrap_or(10) * 2;
    let user = ev.author.id.clone();
    let mut out = vec![react("✅")];
    if xp_on {
        let given = crate::levels::grant(db, &ev.guild, &user, |_| Some(xp));
        if let Some((before, after, total)) = given {
            if after > before {
                out.extend(crate::levels::level_up(db, settings, &ev.guild, &ev.author, ch, after, total));
            }
        }
    }
    let solved = st["solved"].as_i64().unwrap_or(0) + 1;
    let had = st["scores"][&user].as_i64().unwrap_or(0);
    st["scores"][&user] = json!(had + if xp_on { xp } else { 1 });
    // harder problems open up as the round goes on; which one comes next is picked at random
    let top = (2 + solved).min(5);
    let next = problem(roll(1, top).clamp(1, 5) as u8, roll);
    st["solved"] = json!(solved);
    st["text"] = json!(next.text);
    st["answer"] = json!(next.answer);
    st["level"] = json!(next.level);
    st["xp"] = json!(next.xp);
    d.set(&key(ch), &st);
    let won = if xp_on { format!("<@{user}> got it: **+{xp} XP**.") } else { format!("<@{user}> got it!") };
    out.push(post(ch, ask_card(&next, xp_on, Some(&won))));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(text: &str) -> Option<f64> {
        // the arithmetic shown, worked out the plain way (× ÷ − ², √ and ^ as written)
        let t = text.replace('×', "*").replace('−', "-");
        if let Some(n) = t.strip_prefix('√') {
            return n.parse::<f64>().ok().map(f64::sqrt);
        }
        if let Some(b) = t.strip_suffix('²') {
            return b.parse::<f64>().ok().map(|b| b * b);
        }
        if let Some(b) = t.strip_suffix('³') {
            return b.parse::<f64>().ok().map(|b| b * b * b);
        }
        if let Some(k) = t.strip_prefix("2^") {
            return k.parse::<i32>().ok().map(|k| 2f64.powi(k));
        }
        crate::counting::read_number(&t.replace(' ', ""))
    }

    #[test]
    fn every_kind_of_problem_has_the_right_whole_number_answer() {
        let mut seed = 12345u64;
        let mut roll = |lo: i64, hi: i64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            lo + ((seed >> 33) % (hi - lo + 1) as u64) as i64
        };
        for level in 1..=5u8 {
            for _ in 0..400 {
                let p = problem(level, &mut roll);
                assert_eq!(p.level, level);
                assert_eq!(p.answer.fract(), 0.0, "{p:?}");
                assert!(p.xp >= 10 && p.text.len() > 2, "{p:?}");
                if level <= 3 {
                    assert_eq!(eval(&p.text), Some(p.answer), "{p:?}");
                }
                if level == 4 {
                    // put the answer back in and both sides match
                    let eq = p.text.split(": ").nth(1).unwrap();
                    let (left, right) = eq.split_once(" = ").unwrap();
                    let right: f64 = right.parse().unwrap();
                    let left = left.replace('x', &format!("*({})", p.answer)).replace("²", "");
                    let left = if left.starts_with('*') { format!("({0})*({0})", p.answer) } else { left };
                    assert_eq!(
                        crate::counting::read_number(&left.replace(' ', "").replace('−', "-")),
                        Some(right),
                        "{p:?}"
                    );
                }
            }
        }
        // harder is worth more
        assert!(LEVEL_XP.windows(2).all(|w| w[0] < w[1]));
    }
    #[test]
    fn answers_are_read_the_way_people_write_them() {
        assert_eq!(read_answer("42"), Some(42.0));
        assert_eq!(read_answer(" x = 7 "), Some(7.0));
        assert_eq!(read_answer("x=-3"), Some(-3.0));
        assert_eq!(read_answer("−3"), Some(-3.0));
        assert_eq!(read_answer("1,000 easy"), Some(1000.0));
        assert_eq!(read_answer("lol"), None);
        assert_eq!(read_answer("xd"), None);
    }
}
