//! Two-player board games for /fun: tic-tac-toe and Connect Four, against another member or Good Boy.
//! One saved game per message (`bg:<token>`), so a restart loses nothing. Buttons: `fun:bg:<token>:<cell>`.

use crate::store::Data;
use crate::{Action, Area, ButtonEvent, ButtonStyle, Card, Db, Member};
use serde_json::{json, Value};

const MODULE: &str = crate::fun::MODULE;
const ROWS: usize = 6;
const COLS: usize = 7;

fn private(text: &str) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::Games).line(text).private() }]
}

/// The winner's mark on a tic-tac-toe board ("X"/"O"), "draw", or None while the game goes on.
pub fn ttt_result(b: &[String]) -> Option<String> {
    const LINES: [[usize; 3]; 8] =
        [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];
    for l in LINES {
        if !b[l[0]].is_empty() && b[l[0]] == b[l[1]] && b[l[1]] == b[l[2]] {
            return Some(b[l[0]].clone());
        }
    }
    b.iter().all(|c| !c.is_empty()).then(|| "draw".into())
}
/// Good Boy's tic-tac-toe move: win, else block, else the middle, a corner, any square.
pub fn ttt_move(b: &[String], me: &str, them: &str) -> Option<usize> {
    let free: Vec<usize> = (0..9).filter(|i| b[*i].is_empty()).collect();
    for mark in [me, them] {
        for &i in &free {
            let mut t = b.to_vec();
            t[i] = mark.into();
            if ttt_result(&t).as_deref() == Some(mark) {
                return Some(i);
            }
        }
    }
    [4, 0, 2, 6, 8, 1, 3, 5, 7].into_iter().find(|i| free.contains(i))
}
/// Where a piece dropped in this column lands (row index from the top), or None when the column is full.
pub fn c4_drop(b: &[String], col: usize) -> Option<usize> {
    (0..ROWS).rev().find(|r| b[r * COLS + col].is_empty())
}
pub fn c4_result(b: &[String]) -> Option<String> {
    let at = |r: i64, c: i64| -> &str {
        if r < 0 || c < 0 || r >= ROWS as i64 || c >= COLS as i64 {
            ""
        } else {
            &b[r as usize * COLS + c as usize]
        }
    };
    for r in 0..ROWS as i64 {
        for c in 0..COLS as i64 {
            let m = at(r, c);
            if m.is_empty() {
                continue;
            }
            for (dr, dc) in [(0, 1), (1, 0), (1, 1), (1, -1)] {
                if (1..4).all(|k| at(r + dr * k, c + dc * k) == m) {
                    return Some(m.to_string());
                }
            }
        }
    }
    b.iter().all(|c| !c.is_empty()).then(|| "draw".into())
}
/// Good Boy's Connect Four move: win, else block, else nearest the middle that doesn't hand over a win.
pub fn c4_move(b: &[String], me: &str, them: &str) -> Option<usize> {
    let open: Vec<usize> = (0..COLS).filter(|c| c4_drop(b, *c).is_some()).collect();
    let after = |col: usize, mark: &str| {
        let mut t = b.to_vec();
        if let Some(r) = c4_drop(b, col) {
            t[r * COLS + col] = mark.into();
        }
        t
    };
    for mark in [me, them] {
        if let Some(&c) = open.iter().find(|&&c| c4_result(&after(c, mark)).as_deref() == Some(mark)) {
            return Some(c);
        }
    }
    let mut order = open.clone();
    order.sort_by_key(|c| (*c as i64 - 3).abs());
    order
        .iter()
        .copied()
        .find(|&c| {
            let t = after(c, me);
            !open.iter().any(|&o| {
                c4_drop(&t, o).is_some()
                    && c4_result(&{
                        let mut u = t.clone();
                        if let Some(r) = c4_drop(&t, o) {
                            u[r * COLS + o] = them.into();
                        }
                        u
                    })
                    .as_deref()
                        == Some(them)
            })
        })
        .or(order.first().copied())
}

fn board_card(token: &str, g: &Value) -> Card {
    let kind = g["kind"].as_str().unwrap_or("ttt");
    let b: Vec<String> = g["board"]
        .as_array()
        .map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect())
        .unwrap_or_default();
    let (x, o) = (g["x"].as_str().unwrap_or(""), g["o"].as_str().unwrap_or(""));
    let name = |id: &str| if id == "bot" { "Good Boy".to_string() } else { format!("<@{id}>") };
    let done = g["result"].as_str();
    let status = match done {
        Some("draw") => "🤝 It's a draw!".to_string(),
        Some(m) => format!("🏆 {} wins!", name(if m == "X" { x } else { o })),
        None => format!("{}'s turn", name(if g["turn"] == "X" { x } else { o })),
    };
    if kind == "ttt" {
        let mut c = Card::new(Area::Games)
            .title("❌⭕ Tic-tac-toe")
            .line(format!("❌ {} vs ⭕ {}\n{status}", name(x), name(o)))
            .grid(3);
        for (i, cell) in b.iter().enumerate() {
            let (label, style) = match cell.as_str() {
                "X" => ("❌", ButtonStyle::Danger),
                "O" => ("⭕", ButtonStyle::Primary),
                _ => ("·", ButtonStyle::Plain),
            };
            c = c.button_full(format!("fun:bg:{token}:{i}"), label, style, None, done.is_some() || !cell.is_empty());
        }
        return c;
    }
    let rows: Vec<String> = (0..ROWS)
        .map(|r| {
            (0..COLS)
                .map(|c| match b[r * COLS + c].as_str() {
                    "X" => "🔴",
                    "O" => "🟡",
                    _ => "⚫",
                })
                .collect::<String>()
        })
        .collect();
    let mut c = Card::new(Area::Games)
        .title("🔴🟡 Connect Four")
        .line(format!("🔴 {} vs 🟡 {}\n{}\n1️⃣2️⃣3️⃣4️⃣5️⃣6️⃣7️⃣\n{status}", name(x), name(o), rows.join("\n")))
        .grid(4);
    for col in 0..COLS {
        c = c.button_full(
            format!("fun:bg:{token}:{col}"),
            (col + 1).to_string(),
            ButtonStyle::Plain,
            None,
            done.is_some() || c4_drop(&b, col).is_none(),
        );
    }
    c
}

/// A new game: `kind` is "ttt" or "c4"; no opponent (or a bot) means Good Boy plays.
pub fn start(db: &Db, guild: &str, kind: &str, me: &Member, opponent: Option<&Member>, at_ms: i64) -> Card {
    let token = format!("{at_ms:x}");
    let o = opponent.filter(|m| !m.bot && m.id != me.id).map(|m| m.id.clone()).unwrap_or_else(|| "bot".into());
    let cells = if kind == "ttt" { 9 } else { ROWS * COLS };
    let g = json!({ "kind": kind, "x": me.id, "o": o, "turn": "X", "board": vec![""; cells], "result": null });
    Data { db, guild, module: MODULE }.set(&format!("bg:{token}"), &g);
    board_card(&token, &g)
}

pub fn press(db: &Db, ev: &ButtonEvent, token: &str, cell: &str) -> Vec<Action> {
    let d = Data { db, guild: &ev.guild, module: MODULE };
    let key = format!("bg:{token}");
    let Some(mut g) = d.get(&key) else { return private("This game is over.") };
    if g["result"].is_string() {
        return private("This game is over.");
    }
    let (x, o) = (g["x"].as_str().unwrap_or("").to_string(), g["o"].as_str().unwrap_or("").to_string());
    let turn = g["turn"].as_str().unwrap_or("X").to_string();
    if ev.member.id != x && ev.member.id != o {
        return private("You're not in this game. Start your own with `/fun tic-tac-toe` or `/fun connect-four`.");
    }
    if &ev.member.id != if turn == "X" { &x } else { &o } {
        return private("It's not your turn.");
    }
    let kind = g["kind"].as_str().unwrap_or("ttt").to_string();
    let mut b: Vec<String> = g["board"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect())
        .unwrap_or_default();
    let Ok(n) = cell.parse::<usize>() else { return private("That move is not on the board.") };
    let place = |b: &mut Vec<String>, n: usize, mark: &str| -> bool {
        if kind == "ttt" {
            if n >= 9 || !b[n].is_empty() {
                return false;
            }
            b[n] = mark.into();
        } else {
            let Some(r) = (n < COLS).then(|| c4_drop(b, n)).flatten() else { return false };
            b[r * COLS + n] = mark.into();
        }
        true
    };
    if !place(&mut b, n, &turn) {
        return private("That spot is taken.");
    }
    let result = |b: &[String]| if kind == "ttt" { ttt_result(b) } else { c4_result(b) };
    let mut done = result(&b);
    let other = if turn == "X" { "O" } else { "X" };
    if done.is_none() && o == "bot" {
        let mv = if kind == "ttt" { ttt_move(&b, "O", "X") } else { c4_move(&b, "O", "X") };
        if let Some(mv) = mv {
            place(&mut b, mv, "O");
        }
        done = result(&b);
        g["turn"] = json!("X");
    } else {
        g["turn"] = json!(other);
    }
    g["board"] = json!(b);
    g["result"] = json!(done);
    d.set(&key, &g);
    vec![Action::Update { card: board_card(token, &g) }]
}
