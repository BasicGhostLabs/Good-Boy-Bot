//! Texas Hold'em for 2 to 8 members at one table, played with the server's economy coins. It is play money only, and
//! the house takes no cut: every coin in the pot goes to a player.
//!
//! `/poker` posts a table everyone in the channel can see. Members press **Join** to sit down (the buy-in moves from
//! their wallet to their stack), and anyone seated presses **Deal**. Each player's two cards stay private: **My cards**
//! shows them only to that player. The betting is no-limit with side pots for anyone all in. A player who takes too
//! long checks when they can, and folds when they can't. **Cash out** stands up and puts the stack back in the wallet.
//! A table nobody uses for 30 minutes closes by itself and pays everyone back.
//!
//! Saved as `pk:<token>` in the games data, so a restart loses nothing. Buttons: `pk:<what>:<token>`.

use crate::card::group;
use crate::casino::Games;
use crate::store::Data;
use crate::{Action, Area, ButtonEvent, ButtonStyle, Card, CommandEvent, Field, FormEvent, Member};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

pub const MAX_SEATS: usize = 8;
/// A table with no presses for this long closes and pays everyone back.
pub const IDLE_MS: i64 = 30 * 60_000;
/// One press at a time: two players pressing together must not both change the same table.
static LOCK: Mutex<()> = Mutex::new(());

// Cards: 0..52, rank = card / 4 (0 is a two, 12 an ace), suit = card % 4.
const RANKS: [&str; 13] = ["2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"];
const SUITS: [&str; 4] = ["♠️", "♥️", "♦️", "♣️"];
const RANK_NAMES: [(&str, &str); 13] = [
    ("Two", "Twos"),
    ("Three", "Threes"),
    ("Four", "Fours"),
    ("Five", "Fives"),
    ("Six", "Sixes"),
    ("Seven", "Sevens"),
    ("Eight", "Eights"),
    ("Nine", "Nines"),
    ("Ten", "Tens"),
    ("Jack", "Jacks"),
    ("Queen", "Queens"),
    ("King", "Kings"),
    ("Ace", "Aces"),
];

pub fn card_text(c: u8) -> String {
    format!("{}{}", RANKS[(c / 4) as usize], SUITS[(c % 4) as usize])
}
fn cards_text(cs: &[u8]) -> String {
    cs.iter().map(|c| card_text(*c)).collect::<Vec<_>>().join(" ")
}

// Hand values
/// A five-card hand's value: higher is better. The category is the top bits (0 high card ... 8 straight flush).
pub fn value5(cs: &[u8; 5]) -> u32 {
    let mut ranks: Vec<u8> = cs.iter().map(|c| c / 4).collect();
    ranks.sort_unstable_by(|a, b| b.cmp(a));
    let flush = cs.iter().all(|c| c % 4 == cs[0] % 4);
    let mut uniq = ranks.clone();
    uniq.dedup();
    let straight_high = if uniq.len() == 5 && uniq[0] - uniq[4] == 4 {
        Some(uniq[0])
    } else if uniq == [12, 3, 2, 1, 0] {
        Some(3) // A-2-3-4-5: the five is high
    } else {
        None
    };
    // ranks grouped by how many there are, then by rank
    let mut groups: Vec<(u8, u8)> = uniq.iter().map(|r| (ranks.iter().filter(|x| *x == r).count() as u8, *r)).collect();
    groups.sort_unstable_by(|a, b| b.cmp(a));
    let pack = |cat: u32, ks: &[u8]| -> u32 {
        let mut v = cat << 20;
        for (k, r) in ks.iter().take(5).enumerate() {
            v |= (*r as u32) << (16 - 4 * k as u32);
        }
        v
    };
    let by_group: Vec<u8> = groups.iter().map(|g| g.1).collect();
    match (straight_high, flush, groups[0].0, groups.get(1).map(|g| g.0).unwrap_or(0)) {
        (Some(h), true, _, _) => pack(8, &[h]),
        (_, _, 4, _) => pack(7, &by_group),
        (_, _, 3, 2) => pack(6, &by_group),
        (_, true, _, _) => pack(5, &ranks),
        (Some(h), _, _, _) => pack(4, &[h]),
        (_, _, 3, _) => pack(3, &by_group),
        (_, _, 2, 2) => pack(2, &by_group),
        (_, _, 2, _) => pack(1, &by_group),
        _ => pack(0, &ranks),
    }
}
/// The best five of up to seven cards.
pub fn best_value(cs: &[u8]) -> u32 {
    let n = cs.len();
    if n < 5 {
        // before the flop: only a pair or the high cards count
        let mut ranks: Vec<u8> = cs.iter().map(|c| c / 4).collect();
        ranks.sort_unstable_by(|a, b| b.cmp(a));
        let pair = ranks.windows(2).any(|w| w[0] == w[1]);
        let kickers = ranks.iter().take(5).enumerate().fold(0, |v, (k, r)| v | (*r as u32) << (16 - 4 * k as u32));
        return (u32::from(pair) << 20) | kickers;
    }
    let mut best = 0;
    for a in 0..n {
        for b in a + 1..n {
            for c in b + 1..n {
                for d in c + 1..n {
                    for e in d + 1..n {
                        best = best.max(value5(&[cs[a], cs[b], cs[c], cs[d], cs[e]]));
                    }
                }
            }
        }
    }
    best
}
/// A hand's value in words: "Pair of Kings", "Full house, Sevens over Twos".
pub fn value_name(v: u32) -> String {
    let k = |i: u32| ((v >> (16 - 4 * i)) & 0xf) as usize;
    let one = |i: u32| RANK_NAMES[k(i).min(12)].0;
    let many = |i: u32| RANK_NAMES[k(i).min(12)].1;
    match v >> 20 {
        8 if k(0) == 12 => "Royal flush".into(),
        8 => format!("Straight flush, {} high", one(0)),
        7 => format!("Four {}", many(0)),
        6 => format!("Full house, {} over {}", many(0), many(1)),
        5 => format!("Flush, {} high", one(0)),
        4 => format!("Straight, {} high", one(0)),
        3 => format!("Three {}", many(0)),
        2 => format!("Two pair, {} and {}", many(0), many(1)),
        1 => format!("Pair of {}", many(0)),
        _ => format!("{} high", one(0)),
    }
}

// The table
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Seat {
    pub id: String,
    pub name: String,
    pub stack: i64,
    /// In front of them this betting round.
    pub bet: i64,
    /// In the pot this hand (all rounds).
    pub put: i64,
    pub cards: Vec<u8>,
    pub folded: bool,
    pub allin: bool,
    pub acted: bool,
    /// Stood up (cashed out); the seat goes away when the hand ends.
    pub left: bool,
    /// Coins brought to the table in all, for the stats.
    pub bought: i64,
    /// Hands in a row this player let the clock run out.
    #[serde(default)]
    pub timeouts: i64,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub host: String,
    pub buyin: i64,
    pub small: i64,
    pub big: i64,
    pub seats: Vec<Seat>,
    pub deck: Vec<u8>,
    pub board: Vec<u8>,
    /// lobby, preflop, flop, turn, river, done
    pub stage: String,
    pub dealer: usize,
    pub turn: usize,
    /// The bet to match this round.
    pub current: i64,
    pub min_raise: i64,
    pub hand: i64,
    pub turn_at: i64,
    pub at: i64,
    pub channel: String,
    pub message: String,
    /// What happened at the end of the last hand.
    pub result: Vec<String>,
    /// Shown under the table: the last few moves.
    pub moves: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    Fold,
    /// Check when nothing is owed; otherwise call.
    Call,
    RaiseTo(i64),
    AllIn,
}

impl Table {
    pub fn new(host: &Member, buyin: i64, now: i64) -> Table {
        let big = (buyin / 50).max(2);
        Table {
            host: host.id.clone(),
            buyin,
            small: big / 2,
            big,
            stage: "lobby".into(),
            at: now,
            ..Default::default()
        }
    }
    pub fn betting(&self) -> bool {
        matches!(self.stage.as_str(), "preflop" | "flop" | "turn" | "river")
    }
    pub fn pot(&self) -> i64 {
        self.seats.iter().map(|s| s.put).sum()
    }
    fn seat_of(&self, id: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.id == id)
    }
    fn in_hand(&self) -> Vec<usize> {
        (0..self.seats.len()).filter(|&i| !self.seats[i].folded).collect()
    }
    fn needs_action(&self, i: usize) -> bool {
        let s = &self.seats[i];
        !s.folded && !s.allin && (!s.acted || s.bet < self.current)
    }
    /// The next seat after `from` (going around the table) that matches.
    fn next_after(&self, from: usize, ok: impl Fn(usize) -> bool) -> Option<usize> {
        let n = self.seats.len();
        (1..=n).map(|k| (from + k) % n).find(|&i| ok(i))
    }
    fn note(&mut self, line: String) {
        self.moves.push(line);
        let extra = self.moves.len().saturating_sub(4);
        self.moves.drain(..extra);
    }
    /// Starts a hand: needs two players with chips. `rng(n)` gives 0..n.
    pub fn deal(&mut self, now: i64, rng: &mut dyn FnMut(u32) -> u32) -> Result<(), String> {
        if self.betting() {
            return Err("A hand is already being played.".into());
        }
        // seats that stood up go away now; the dealer button stays with the same person when it can
        let dealer_id = self.seats.get(self.dealer).map(|s| s.id.clone());
        self.seats.retain(|s| !s.left);
        let ready = self.seats.iter().filter(|s| s.stack > 0).count();
        if ready < 2 {
            return Err("At least 2 players with chips are needed to deal.".into());
        }
        for s in &mut self.seats {
            s.bet = 0;
            s.put = 0;
            s.cards.clear();
            s.folded = s.stack == 0;
            s.allin = false;
            s.acted = false;
        }
        let playing = |t: &Table, i: usize| !t.seats[i].folded;
        let old = dealer_id.and_then(|d| self.seat_of(&d));
        self.dealer = match (self.hand, old) {
            (0, _) => (0..self.seats.len()).find(|&i| playing(self, i)).unwrap_or(0),
            (_, Some(o)) => self.next_after(o, |i| playing(self, i)).unwrap_or(0),
            (_, None) => {
                let start = self.dealer.min(self.seats.len()) + self.seats.len() - 1;
                self.next_after(start % self.seats.len(), |i| playing(self, i)).unwrap_or(0)
            }
        };
        let mut deck: Vec<u8> = (0..52).collect();
        for i in (1..deck.len()).rev() {
            let j = (rng(i as u32 + 1) as usize).min(i);
            deck.swap(i, j);
        }
        self.deck = deck;
        self.board.clear();
        for _ in 0..2 {
            for k in 0..self.seats.len() {
                let i = (self.dealer + 1 + k) % self.seats.len();
                if playing(self, i) {
                    let c = self.deck.pop().unwrap_or(0);
                    self.seats[i].cards.push(c);
                }
            }
        }
        // heads-up, the dealer posts the small blind and acts first before the flop
        let heads_up = ready == 2;
        let sb = if heads_up { self.dealer } else { self.next_after(self.dealer, |i| playing(self, i)).unwrap_or(0) };
        let bb = self.next_after(sb, |i| playing(self, i)).unwrap_or(0);
        self.post(sb, self.small);
        self.post(bb, self.big);
        self.current = self.big;
        self.min_raise = self.big;
        self.stage = "preflop".into();
        self.hand += 1;
        self.result.clear();
        self.moves.clear();
        self.turn = self.next_after(bb, |i| self.needs_action(i)).unwrap_or(bb);
        self.turn_at = now;
        self.at = now;
        // everyone all in on the blinds: nothing to decide
        if !(0..self.seats.len()).any(|i| self.needs_action(i)) {
            self.finish_round();
        }
        Ok(())
    }
    fn post(&mut self, i: usize, amount: i64) {
        let s = &mut self.seats[i];
        let a = amount.min(s.stack);
        s.stack -= a;
        s.bet += a;
        s.put += a;
        s.allin = s.stack == 0;
    }
    /// What the player to act owes to stay in.
    pub fn to_call(&self) -> i64 {
        self.seats.get(self.turn).map(|s| (self.current - s.bet).min(s.stack).max(0)).unwrap_or(0)
    }
    /// The smallest "raise to" allowed now.
    pub fn min_raise_to(&self) -> i64 {
        self.current + self.min_raise
    }
    /// A move by the member whose turn it is.
    pub fn act(&mut self, who: &str, mv: Move, now: i64) -> Result<(), String> {
        if !self.betting() {
            return Err("No hand is being played. Press **Deal** to start one.".into());
        }
        let Some(i) = self.seat_of(who) else { return Err("You're not at this table.".into()) };
        if i != self.turn {
            return Err(format!("It's {}'s turn.", self.seats[self.turn].name));
        }
        let owed = self.current - self.seats[i].bet;
        let name = self.seats[i].name.clone();
        match mv {
            Move::Fold => {
                self.seats[i].folded = true;
                self.note(format!("{name} folded."));
            }
            Move::Call if owed <= 0 => self.note(format!("{name} checked.")),
            Move::Call => {
                let a = owed.min(self.seats[i].stack);
                self.post(i, a);
                self.note(if self.seats[i].allin {
                    format!("{name} called {} and is all in.", group(a))
                } else {
                    format!("{name} called {}.", group(a))
                });
            }
            Move::RaiseTo(to) => {
                let s = &self.seats[i];
                if to >= s.bet + s.stack {
                    return self.act(who, Move::AllIn, now);
                }
                if to <= self.current {
                    return Err(format!("Raise to more than {}, or press Call.", group(self.current)));
                }
                if to < self.min_raise_to() {
                    return Err(format!("The smallest raise is to {}.", group(self.min_raise_to())));
                }
                let add = to - s.bet;
                self.post(i, add);
                self.min_raise = to - self.current;
                self.current = to;
                self.reopen(i);
                self.note(format!("{name} raised to {}.", group(to)));
            }
            Move::AllIn => {
                let s = &self.seats[i];
                let to = s.bet + s.stack;
                self.post(i, s.stack);
                if to > self.current {
                    if to - self.current >= self.min_raise {
                        self.min_raise = to - self.current;
                    }
                    self.current = to;
                    self.reopen(i);
                }
                self.note(format!("{name} is all in for {}.", group(to)));
            }
        }
        self.seats[i].acted = true;
        self.seats[i].timeouts = 0;
        self.at = now;
        self.advance(now);
        Ok(())
    }
    /// Everyone else has to answer a raise.
    fn reopen(&mut self, by: usize) {
        for (k, s) in self.seats.iter_mut().enumerate() {
            if k != by && !s.folded && !s.allin {
                s.acted = false;
            }
        }
    }
    fn advance(&mut self, now: i64) {
        if self.in_hand().len() <= 1 {
            self.finish_round();
            return;
        }
        match self.next_after(self.turn, |i| self.needs_action(i)) {
            Some(next) => {
                self.turn = next;
                self.turn_at = now;
            }
            None => {
                self.finish_round();
                if self.betting() {
                    self.turn_at = now;
                }
            }
        }
    }
    /// The betting round is over: the next card, or the showdown.
    fn finish_round(&mut self) {
        loop {
            if self.in_hand().len() <= 1 {
                return self.showdown();
            }
            for s in &mut self.seats {
                s.bet = 0;
                s.acted = false;
            }
            self.current = 0;
            self.min_raise = self.big;
            let (next, cards) = match self.stage.as_str() {
                "preflop" => ("flop", 3),
                "flop" => ("turn", 1),
                "turn" => ("river", 1),
                _ => return self.showdown(),
            };
            self.stage = next.into();
            for _ in 0..cards {
                let c = self.deck.pop().unwrap_or(0);
                self.board.push(c);
            }
            // with at most one player able to bet, the rest of the cards just come out
            let can_bet = (0..self.seats.len()).filter(|&i| !self.seats[i].folded && !self.seats[i].allin).count();
            if can_bet >= 2 {
                self.turn = self.next_after(self.dealer, |i| self.needs_action(i)).unwrap_or(self.turn);
                return;
            }
        }
    }
    /// Pays the pot (and any side pots) and ends the hand.
    fn showdown(&mut self) {
        let live = self.in_hand();
        let shown = live.len() > 1;
        let mut won = vec![0i64; self.seats.len()];
        let values: Vec<u32> = (0..self.seats.len())
            .map(|i| {
                let mut all = self.seats[i].cards.clone();
                all.extend(&self.board);
                best_value(&all)
            })
            .collect();
        // one pot per all-in level
        let mut levels: Vec<i64> = self.seats.iter().map(|s| s.put).filter(|p| *p > 0).collect();
        levels.sort_unstable();
        levels.dedup();
        let mut prev = 0;
        for level in levels {
            let part: Vec<i64> = self.seats.iter().map(|s| s.put.min(level) - s.put.min(prev)).collect();
            let amount: i64 = part.iter().sum();
            let eligible: Vec<usize> = live.iter().copied().filter(|&i| self.seats[i].put >= level).collect();
            prev = level;
            if amount == 0 {
                continue;
            }
            if eligible.is_empty() {
                // nobody still in the hand put this much in: it goes back to whoever did
                for (i, p) in part.iter().enumerate() {
                    won[i] += p;
                }
                continue;
            }
            let best = eligible.iter().map(|&i| values[i]).max().unwrap_or(0);
            let mut winners: Vec<usize> = eligible.into_iter().filter(|&i| !shown || values[i] == best).collect();
            // odd coins go to the first winner after the dealer
            let n = self.seats.len();
            winners.sort_by_key(|&i| (i + n - self.dealer - 1) % n);
            let share = amount / winners.len() as i64;
            let mut left = amount - share * winners.len() as i64;
            for &w in &winners {
                won[w] += share + if left > 0 { 1 } else { 0 };
                left -= 1;
            }
        }
        let mut lines = Vec::new();
        if shown {
            for &i in &live {
                lines.push(format!(
                    "{} **{}** · {} · {}",
                    if won[i] > 0 { "🏆" } else { "▫️" },
                    self.seats[i].name,
                    cards_text(&self.seats[i].cards),
                    value_name(values[i])
                ));
            }
        }
        for (i, w) in won.iter().enumerate() {
            if *w > 0 {
                let profit = w - self.seats[i].put;
                lines.push(format!(
                    "💰 **{}** wins **{}**{}",
                    self.seats[i].name,
                    group(*w),
                    if !shown {
                        " (everyone else folded)".to_string()
                    } else if profit < 0 {
                        " back".into()
                    } else {
                        String::new()
                    }
                ));
            }
            self.seats[i].stack += w;
        }
        self.result = lines;
        self.stage = "done".into();
        for s in &mut self.seats {
            s.bet = 0;
            s.put = 0;
        }
        self.current = 0;
    }
    /// The player to act ran out of time: they check if they can, otherwise fold.
    pub fn time_out(&mut self, now: i64) {
        if !self.betting() {
            return;
        }
        let i = self.turn;
        let id = self.seats[i].id.clone();
        let name = self.seats[i].name.clone();
        let mv = if self.current - self.seats[i].bet <= 0 { Move::Call } else { Move::Fold };
        let _ = self.act(&id, mv, now);
        self.seats[i].timeouts += 1;
        if let Some(last) = self.moves.last_mut() {
            *last = format!("⌛ {name} took too long and {}.", if mv == Move::Fold { "folded" } else { "checked" });
        }
    }
}

// Discord: the table card, the buttons, the commands
fn private(text: impl Into<String>) -> Vec<Action> {
    vec![Action::Reply { card: Card::new(Area::Games).line(text.into()).private() }]
}
fn key(token: &str) -> String {
    format!("pk:{token}")
}
fn load(d: &Data, token: &str) -> Option<Table> {
    d.get(&key(token)).and_then(|v| serde_json::from_value(v).ok())
}
fn save(d: &Data, token: &str, t: &Table) {
    d.set(&key(token), &serde_json::to_value(t).unwrap_or_default());
}
fn turn_ms(g: &Games) -> i64 {
    g.int("pokerTurnSeconds").clamp(15, 600) * 1000
}

pub fn table_card(g: &Games, token: &str, t: &Table, now: i64) -> Card {
    let coin = |n: i64| g.coins(n);
    let mut card = Card::new(Area::Games).title(if t.hand == 0 {
        "🃏 Poker table".to_string()
    } else {
        format!("🃏 Poker · Hand {}", t.hand)
    });
    card = card.line(format!("Texas Hold'em · Buy-in {} · Blinds {}/{}", coin(t.buyin), group(t.small), group(t.big)));
    if t.betting() || (t.stage == "done" && !t.board.is_empty()) {
        let mut board: Vec<String> = t.board.iter().map(|c| card_text(*c)).collect();
        while board.len() < 5 {
            board.push("▫️".into());
        }
        let pot = if t.betting() { t.pot() } else { 0 };
        card = card.line(format!(
            "**Board** {}{}",
            board.join(" "),
            if pot > 0 { format!("\n**Pot** {}", coin(pot)) } else { String::new() }
        ));
    }
    let seats: Vec<String> = t
        .seats
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mark = if t.betting() && i == t.turn {
                "➡️"
            } else if t.hand > 0 && i == t.dealer {
                "🔘"
            } else {
                "🪑"
            };
            let state = if s.left {
                " · Cashed out".to_string()
            } else if t.betting() && s.folded && s.cards.is_empty() {
                " · Waiting for the next hand".into()
            } else if t.betting() && s.folded {
                " · Folded".into()
            } else if s.allin && t.betting() {
                " · All in".into()
            } else if s.stack == 0 && !t.betting() {
                " · Out of chips".into()
            } else {
                String::new()
            };
            let bet = if t.betting() && s.bet > 0 { format!(" · Bet {}", group(s.bet)) } else { String::new() };
            format!("{mark} **{}** · {}{bet}{state}", s.name, group(s.stack))
        })
        .collect();
    card = card.line(if seats.is_empty() { "*No one is seated yet.*".to_string() } else { seats.join("\n") });
    if !t.moves.is_empty() && t.hand > 0 {
        card = card.line(format!("-# {}", t.moves.join(" · ")));
    }
    if t.stage == "done" && !t.result.is_empty() {
        card = card.line(t.result.join("\n"));
    }
    let left_s = ((t.turn_at + turn_ms(g) - now) / 1000).max(0);
    let foot = match t.stage.as_str() {
        "lobby" => format!(
            "-# Press **Join** to sit down ({} seats). Anyone seated can press **Deal** once 2 or more are in. Play money only.",
            MAX_SEATS
        ),
        "done" => "-# Press **Next hand** to deal again, **Join** to sit down or buy back in, or **Cash out** to stand up.".into(),
        _ => {
            let s = &t.seats[t.turn];
            let owed = t.to_call();
            format!(
                "-# {}'s turn · {} · About {left_s}s left",
                s.name,
                if owed > 0 { format!("{} to call", group(owed)) } else { "Can check".into() }
            )
        }
    };
    card = card.line(foot);
    let b = |what: &str| format!("pk:{what}:{token}");
    if t.betting() {
        let owed = t.to_call();
        card = card
            .button_with(b("fold"), "Fold", ButtonStyle::Danger, None)
            .button_with(
                b("call"),
                if owed > 0 { format!("Call {}", group(owed)) } else { "Check".into() },
                ButtonStyle::Good,
                None,
            )
            .button_with(b("raise"), "Raise", ButtonStyle::Primary, None)
            .button_with(b("allin"), "All in", ButtonStyle::Plain, None)
            .button_with(b("cards"), "My cards", ButtonStyle::Plain, Some("🂠".into()))
            .button_with(b("join"), "Join", ButtonStyle::Plain, None)
            .button_with(b("leave"), "Cash out", ButtonStyle::Plain, None);
    } else {
        card = card
            .button_with(b("join"), format!("Join ({})", group(t.buyin)), ButtonStyle::Good, None)
            .button_with(
                b("deal"),
                if t.hand == 0 { "Deal" } else { "Next hand" },
                ButtonStyle::Primary,
                Some("🃏".into()),
            )
            .button_with(b("leave"), "Cash out", ButtonStyle::Plain, None);
    }
    card
}

/// `/poker [buy-in]`: opens a table and seats the member who opened it.
pub fn command(g: &Games, ev: &CommandEvent) -> Vec<Action> {
    if !g.on("poker") {
        return private("Poker is turned off in this server.");
    }
    let raw = ev.args.get("buyin").map(String::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("1000");
    let buyin = match crate::money::parse_amount(raw, None, (g.int("minBet") * 10).max(20), g.int("maxBet").max(20)) {
        Ok(n) => n,
        Err(e) => return private(e),
    };
    let token = format!("{:x}{}", ev.at_ms, &ev.member.id[ev.member.id.len().saturating_sub(3)..]);
    let mut t = Table::new(&ev.member, buyin, ev.at_ms);
    t.channel = ev.place.channel.clone();
    if let Err(e) = sit(g, &mut t, &ev.member) {
        return private(e);
    }
    let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    save(&g.data(), &token, &t);
    vec![Action::Reply { card: table_card(g, &token, &t, ev.at_ms) }]
}
/// Sits a member down, or buys them back in when they are out of chips.
fn sit(g: &Games, t: &mut Table, who: &Member) -> Result<String, String> {
    let at = t.seat_of(&who.id);
    if let Some(i) = at {
        let s = &t.seats[i];
        if s.left {
            return Err("You cashed out of this hand. You can sit down again once it ends.".into());
        }
        if s.stack > 0 || (t.betting() && !s.folded) {
            return Err("You're already at this table.".into());
        }
    } else if t.seats.iter().filter(|s| !s.left).count() >= MAX_SEATS {
        return Err(format!("This table is full ({MAX_SEATS} players)."));
    }
    g.take(who, t.buyin, "poker buy-in")?;
    let i = match at {
        Some(i) => i,
        None => {
            t.seats.push(Seat {
                id: who.id.clone(),
                name: if who.name.is_empty() {
                    "Player".into()
                } else {
                    who.name.replace(['*', '_', '`', '~', '|', '>', '@'], "")
                },
                folded: t.betting(),
                ..Default::default()
            });
            t.seats.len() - 1
        }
    };
    t.seats[i].stack += t.buyin;
    t.seats[i].bought += t.buyin;
    Ok(if at.is_some() {
        format!("{} bought back in.", t.seats[i].name)
    } else {
        format!("{} sat down.", t.seats[i].name)
    })
}
/// Stands a member up: their stack goes back to their wallet. Mid-hand, they fold first.
fn cash_out(g: &Games, t: &mut Table, who: &str, now: i64) -> Option<i64> {
    let i = t.seat_of(who)?;
    if t.seats[i].left {
        return None;
    }
    if t.betting() && !t.seats[i].folded {
        if t.turn == i {
            let _ = t.act(who, Move::Fold, now);
        } else {
            t.seats[i].folded = true;
            if t.in_hand().len() <= 1 {
                t.finish_round();
            }
        }
    }
    let s = &mut t.seats[i];
    let cash = s.stack;
    s.stack = 0;
    s.left = true;
    if cash > 0 {
        g.give(&s.id, cash, "poker cash out");
    }
    let _ = g.db.get().game_record(g.guild, &s.id, "poker", s.bought, cash);
    if !t.betting() {
        t.seats.retain(|s| !s.left);
        if t.dealer >= t.seats.len() {
            t.dealer = 0;
        }
    }
    Some(cash)
}

pub fn press(g: &Games, ev: &ButtonEvent, rng: &mut dyn FnMut(u32) -> u32) -> Vec<Action> {
    let mut parts = ev.id.splitn(3, ':');
    let (_, what, token) = (parts.next(), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let now = ev.at_ms;
    let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let d = g.data();
    let Some(mut t) = load(&d, token) else { return private("This table has closed. Open a new one with `/poker`.") };
    if !ev.message.is_empty() {
        t.message = ev.message.clone();
        t.channel = ev.place.channel.clone();
    }
    let me = ev.member.id.as_str();
    let seated = t.seat_of(me).is_some_and(|i| !t.seats[i].left);
    let result: Result<Option<String>, String> = match what {
        "cards" => {
            let Some(i) = t.seat_of(me).filter(|_| seated) else {
                return private("You're not at this table. Press **Join** to sit down.");
            };
            let s = &t.seats[i];
            if s.cards.is_empty() {
                return private("You're not in this hand. You'll get cards when the next one is dealt.");
            }
            let mut all = s.cards.clone();
            all.extend(&t.board);
            let mut line = format!("🂠 Your cards: **{}**", cards_text(&s.cards));
            line.push_str(&format!("\nBest hand now: **{}**", value_name(best_value(&all))));
            if s.folded {
                line.push_str("\n-# You folded this hand.");
            }
            return private(line);
        }
        "raise" => {
            if !t.betting() || t.seats.get(t.turn).map(|s| s.id.as_str()) != Some(me) {
                return private(if seated { "It's not your turn." } else { "You're not at this table." });
            }
            let s = &t.seats[t.turn];
            let most = s.bet + s.stack;
            let least = t.min_raise_to().min(most);
            return vec![Action::Form {
                id: format!("pkr:{token}"),
                title: "Raise".into(),
                fields: vec![Field {
                    id: "to".into(),
                    label: "Raise to how much in all?".into(),
                    required: true,
                    max: 12,
                    value: Some(least.to_string()),
                    placeholder: Some(format!("From {} up to {} (all in)", group(least), group(most))),
                    ..Default::default()
                }],
            }];
        }
        "fold" | "call" | "allin" => {
            if !seated {
                return private("You're not at this table. Press **Join** to sit down.");
            }
            let mv = match what {
                "fold" => Move::Fold,
                "call" => Move::Call,
                _ => Move::AllIn,
            };
            t.act(me, mv, now).map(|_| None)
        }
        "join" => sit(g, &mut t, &ev.member).map(Some),
        "deal" => {
            if !seated {
                return private("Only players at the table can deal. Press **Join** to sit down.");
            }
            t.deal(now, rng).map(|_| None)
        }
        "leave" => match cash_out(g, &mut t, me, now) {
            Some(cash) => Ok(Some(format!("{} cashed out {}.", ev.member.name, group(cash)))),
            None => return private("You're not at this table."),
        },
        _ => return private("That button is no longer active."),
    };
    match result {
        Err(e) => private(e),
        Ok(note) => {
            if let Some(n) = note {
                t.note(n);
            }
            t.at = now;
            if t.seats.is_empty() {
                d.delete(&key(token));
                return vec![Action::Update {
                    card: Card::new(Area::Games)
                        .title("🃏 Poker table")
                        .line("Everyone cashed out. This table is closed."),
                }];
            }
            save(&d, token, &t);
            vec![Action::Update { card: table_card(g, token, &t, now) }]
        }
    }
}
/// The Raise popup.
pub fn raise_form(g: &Games, ev: &FormEvent) -> Vec<Action> {
    let token = ev.id.strip_prefix("pkr:").unwrap_or("");
    let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let d = g.data();
    let Some(mut t) = load(&d, token) else { return private("This table has closed.") };
    let raw = ev.values.get("to").map(String::as_str).unwrap_or("");
    let Some(i) = t.seat_of(&ev.member.id) else { return private("You're not at this table.") };
    let have = t.seats[i].bet + t.seats[i].stack;
    let to = match crate::money::parse_amount(raw, Some(have), 1, have.max(1)) {
        Ok(n) => n,
        Err(e) => return private(e),
    };
    if let Err(e) = t.act(&ev.member.id, Move::RaiseTo(to), ev.at_ms) {
        return private(e);
    }
    save(&d, token, &t);
    vec![Action::Update { card: table_card(g, token, &t, ev.at_ms) }]
}
/// Every tick: players who ran out of time, and tables nobody uses any more.
pub fn due(g: &Games, now: i64) -> Vec<Action> {
    let _guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let d = g.data();
    let mut out = Vec::new();
    for (k, v) in d.list("pk:") {
        let token = &k[3..];
        let Ok(mut t) = serde_json::from_value::<Table>(v) else {
            d.delete(&k);
            continue;
        };
        if now - t.at > IDLE_MS && !t.betting() || now - t.at > 2 * IDLE_MS {
            // closed: everyone gets their chips back
            let ids: Vec<String> = t.seats.iter().filter(|s| !s.left).map(|s| s.id.clone()).collect();
            if t.betting() {
                // a hand left hanging: what each player put in this hand comes back too
                for s in &mut t.seats {
                    s.stack += s.put;
                    s.put = 0;
                }
                t.stage = "done".into();
            }
            for id in ids {
                cash_out(g, &mut t, &id, now);
            }
            d.delete(&k);
            if !t.message.is_empty() {
                out.push(Action::Edit {
                    channel: t.channel.clone(),
                    message: t.message.clone(),
                    card: Card::new(Area::Games)
                        .title("🃏 Poker table")
                        .line("This table closed after 30 quiet minutes. Everyone's chips went back to their wallets."),
                });
            }
            continue;
        }
        if t.betting() && now - t.turn_at > turn_ms(g) {
            t.time_out(now);
            save(&d, token, &t);
            if !t.message.is_empty() {
                out.push(Action::Edit {
                    channel: t.channel.clone(),
                    message: t.message.clone(),
                    card: table_card(g, token, &t, now),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(s: &str) -> u8 {
        let (r, su) = s.split_at(s.len() - 1);
        let r = if r == "T" { "10" } else { r };
        let rank = RANKS.iter().position(|x| *x == r).unwrap() as u8;
        let suit = "shdc".find(su).unwrap() as u8;
        rank * 4 + suit
    }
    fn hand(s: &str) -> Vec<u8> {
        s.split(' ').map(c).collect()
    }
    #[test]
    fn hands_rank_in_the_right_order() {
        let order = [
            "2s 4d 6h 8c Ts Jd Kh", // high card
            "2s 2d 6h 8c Ts Jd Kh", // pair
            "2s 2d 6h 6c Ts Jd Kh", // two pair
            "2s 2d 2h 8c Ts Jd Kh", // three of a kind
            "As 2d 3h 4c 5s Jd Kh", // straight, five high
            "9s Td Jh Qc Ks 2d 3h", // straight, king high
            "2h 4h 6h 8h Th Jd Kc", // flush
            "2s 2d 2h 8c 8s Jd Kh", // full house
            "2s 2d 2h 2c Ts Jd Kh", // four of a kind
            "5h 6h 7h 8h 9h 2d 2c", // straight flush
            "Th Jh Qh Kh Ah 2d 2c", // royal flush
        ];
        let values: Vec<u32> = order.iter().map(|h| best_value(&hand(h))).collect();
        for w in values.windows(2) {
            assert!(w[0] < w[1], "{values:?}");
        }
        assert_eq!(value_name(values[1]), "Pair of Twos");
        assert_eq!(value_name(values[4]), "Straight, Five high");
        assert_eq!(value_name(values[7]), "Full house, Twos over Eights");
        assert_eq!(value_name(values[10]), "Royal flush");
        // kickers decide between the same pair
        assert!(best_value(&hand("As Ad Kh 8c 4s 3d 2h")) > best_value(&hand("Ah Ac Qh 8d 4c 3s 2d")));
        // the board plays: a tie
        assert_eq!(best_value(&hand("2s 3d Ah Kh Qh Jh Th")), best_value(&hand("4s 5d Ah Kh Qh Jh Th")));
    }

    fn table(stacks: &[i64]) -> Table {
        let host = Member { id: "p0".into(), name: "P0".into(), ..Default::default() };
        let mut t = Table::new(&host, 1000, 0);
        for (k, st) in stacks.iter().enumerate() {
            t.seats.push(Seat {
                id: format!("p{k}"),
                name: format!("P{k}"),
                stack: *st,
                bought: *st,
                ..Default::default()
            });
        }
        t
    }
    fn rig(t: &mut Table, holes: &[&str], board: &str) {
        for (s, h) in t.seats.iter_mut().zip(holes) {
            s.cards = hand(h);
        }
        t.deck = hand(board).into_iter().rev().collect();
    }
    fn total(t: &Table) -> i64 {
        t.seats.iter().map(|s| s.stack + s.put).sum()
    }
    #[test]
    fn side_pots_pay_the_short_stack_only_what_it_could_win() {
        let mut t = table(&[100, 300, 300]);
        t.deal(0, &mut |_| 0).unwrap();
        rig(&mut t, &["As Ad", "Ks Kd", "2c 7h"], "3s 8d 9h Jc 4h");
        let start = total(&t);
        while t.betting() {
            let who = t.seats[t.turn].id.clone();
            t.act(&who, Move::AllIn, 1).unwrap();
        }
        assert_eq!(t.stage, "done");
        let stacks: Vec<i64> = t.seats.iter().map(|s| s.stack).collect();
        assert_eq!(stacks, [300, 400, 0], "{:?}", t.result);
        assert_eq!(stacks.iter().sum::<i64>(), start);
        assert!(t.result.iter().any(|l| l.contains("Pair of Aces")), "{:?}", t.result);
    }
    #[test]
    fn a_tie_splits_the_pot() {
        let mut t = table(&[200, 200]);
        t.deal(0, &mut |_| 0).unwrap();
        rig(&mut t, &["2s 3d", "4s 5d"], "Ah Kh Qh Jh Th");
        while t.betting() {
            let who = t.seats[t.turn].id.clone();
            t.act(&who, Move::Call, 1).unwrap();
        }
        assert_eq!(t.seats.iter().map(|s| s.stack).collect::<Vec<_>>(), [200, 200]);
    }
    #[test]
    fn betting_follows_the_rules() {
        let mut t = table(&[1000, 1000, 1000]);
        t.deal(0, &mut |_| 0).unwrap();
        // dealer P0, small blind P1, big blind P2: P0 acts first before the flop
        assert_eq!((t.dealer, t.turn, t.current, t.pot()), (0, 0, 20, 30));
        assert!(t.act("p1", Move::Call, 1).unwrap_err().contains("P0's turn"));
        assert!(t.act("p0", Move::RaiseTo(30), 1).unwrap_err().contains("smallest raise is to 40"));
        t.act("p0", Move::RaiseTo(60), 1).unwrap();
        assert_eq!((t.current, t.min_raise, t.turn), (60, 40, 1));
        t.act("p1", Move::Fold, 1).unwrap();
        t.act("p2", Move::Call, 1).unwrap();
        // the flop: the first player still in after the dealer acts first, and nothing is owed
        assert_eq!((t.stage.as_str(), t.board.len(), t.turn, t.to_call()), ("flop", 3, 2, 0));
        t.act("p2", Move::Call, 1).unwrap(); // check
        t.act("p0", Move::RaiseTo(100), 1).unwrap();
        t.act("p2", Move::Fold, 1).unwrap();
        // everyone else folded: P0 takes the pot without showing
        assert_eq!(t.stage, "done");
        assert_eq!(t.seats.iter().map(|s| s.stack).collect::<Vec<_>>(), [1070, 990, 940]);
        assert!(t.result[0].contains("everyone else folded"), "{:?}", t.result);
        // the next hand moves the button on
        t.deal(2, &mut |_| 0).unwrap();
        assert_eq!(t.dealer, 1);
    }
    #[test]
    fn heads_up_the_dealer_posts_the_small_blind_and_the_big_blind_gets_its_option() {
        let mut t = table(&[500, 500]);
        t.deal(0, &mut |_| 0).unwrap();
        assert_eq!((t.dealer, t.turn), (0, 0));
        assert_eq!((t.seats[0].bet, t.seats[1].bet), (10, 20));
        t.act("p0", Move::Call, 1).unwrap();
        // the big blind may still raise or check
        assert_eq!((t.stage.as_str(), t.turn), ("preflop", 1));
        t.act("p1", Move::Call, 1).unwrap();
        assert_eq!(t.stage, "flop");
        // after the flop the big blind (not the dealer) goes first
        assert_eq!(t.turn, 1);
    }
    #[test]
    fn running_out_of_time_checks_or_folds() {
        let mut t = table(&[500, 500, 500]);
        t.deal(0, &mut |_| 0).unwrap();
        t.time_out(5);
        assert!(t.seats[0].folded, "owed the big blind, so folded");
        assert!(t.moves.last().unwrap().contains("took too long and folded"));
        t.act("p1", Move::Call, 6).unwrap();
        t.time_out(7);
        assert!(!t.seats[2].folded && t.stage == "flop", "the big blind owed nothing, so checked");
    }
}
