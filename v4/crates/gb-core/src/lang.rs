//! Good Boy in other languages.
//!
//! The code is written in English. Each other language is a list of English text and its translation, one pair per
//! line, in `assets/lang/<code>.tsv`. A server picks its language in the settings, and everything the bot sends there
//! is translated on the way out. Text that is not on the list yet stays in English, so a half-finished list is safe.
//!
//! A line of the list looks like this (<TAB> is a tab between the two sides):
//!
//! ```text
//! You only have {}.<TAB>Masz tylko {}.
//! You caught {} fish.<TAB>Złowiono {1} {1|rybę|ryby|ryb}.
//! ```
//!
//! `{}` holds whatever the code puts there (a number, a name). The translation uses `{}` in the same order, or
//! `{1}`, `{2}` to put them in another order. `{1|one|few|many}` picks the word that goes with the number in hole 1
//! (Polish has three forms: 1 ryba, 2 ryby, 5 ryb). What fills a hole is translated too when it is on the list
//! (a rarity, a module name), and numbers are written the local way (1 000 and 2,5 in Polish).
//!
//! Discord's own command list uses the same lists: each command's description is sent with its translations, so
//! members whose Discord is set to Polish see Polish descriptions in any server.

use crate::settings::{Def, Fallback, Kind};
use crate::{Action, Card};
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const MODULE: &str = "core";
#[rustfmt::skip]
pub static SETTINGS: &[Def] = &[
    Def { key: "language", label: "Language", kind: Kind::Select(&["en", "pl", "auto"]), default: Fallback::Str("en") },
];
/// (code, name in that language, Discord's locale for it, the list).
pub const LANGUAGES: &[(&str, &str, &str, &str)] = &[("pl", "Polski", "pl", include_str!("../assets/lang/pl.tsv"))];

enum Piece {
    Text(String),
    Hole(usize),
    /// The word for the number in a hole: one, few, many.
    Plural(usize, [String; 3]),
}
struct Template {
    re: Regex,
    out: Vec<Piece>,
    /// The longest fixed part of the English, to skip templates that can't match.
    must: String,
}
#[derive(Default)]
pub struct Catalog {
    code: String,
    exact: HashMap<String, Vec<Piece>>,
    templates: Vec<Template>,
    /// Templates by the fixed text they start with.
    by_lead: HashMap<String, Vec<usize>>,
    longest_lead: usize,
    /// Templates that start with a hole.
    floating: Vec<usize>,
}

fn parse_out(s: &str, holes: usize) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut next = 0;
    let mut rest = s;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|c| c + open) else { break };
        text.push_str(&rest[..open]);
        let inside = &rest[open + 1..close];
        let piece = if inside.is_empty() {
            next += 1;
            Some(Piece::Hole(next - 1))
        } else if let Ok(n) = inside.parse::<usize>() {
            Some(Piece::Hole(n.saturating_sub(1)))
        } else if let Some((n, forms)) = inside.split_once('|') {
            let f: Vec<&str> = forms.split('|').collect();
            n.parse::<usize>()
                .ok()
                .filter(|_| f.len() == 3)
                .map(|n| Piece::Plural(n.saturating_sub(1), [f[0].to_string(), f[1].to_string(), f[2].to_string()]))
        } else {
            None
        };
        match piece {
            Some(p) => {
                if !text.is_empty() {
                    out.push(Piece::Text(std::mem::take(&mut text)));
                }
                out.push(p);
            }
            None => text.push_str(&rest[open..=close]),
        }
        rest = &rest[close + 1..];
    }
    text.push_str(rest);
    if !text.is_empty() {
        out.push(Piece::Text(text));
    }
    let _ = holes;
    out
}

impl Catalog {
    pub fn parse(code: &str, list: &str) -> Catalog {
        let mut c = Catalog { code: code.into(), ..Default::default() };
        for line in list.lines() {
            if line.trim().is_empty() || line.starts_with("# ") {
                continue;
            }
            let Some((en, tr)) = line.split_once('\t') else { continue };
            let (en, tr) = (en.replace("\\n", "\n"), tr.trim_end().replace("\\n", "\n"));
            if tr.is_empty() || en == tr {
                continue;
            }
            let parts: Vec<&str> = en.split("{}").collect();
            let holes = parts.len() - 1;
            let out = parse_out(&tr, holes);
            if holes == 0 {
                c.exact.insert(en, out);
                continue;
            }
            // a hole is at least one character; fixed text has to match exactly
            let pattern = format!("(?s)^{}$", parts.iter().map(|p| regex::escape(p)).collect::<Vec<_>>().join("(.*?)"));
            let Ok(re) = Regex::new(&pattern) else { continue };
            let must = parts.iter().max_by_key(|p| p.len()).map(|p| p.to_string()).unwrap_or_default();
            if must.chars().filter(|ch| ch.is_alphabetic()).count() < 2 {
                continue; // "{} · {}": nothing to translate
            }
            let k = c.templates.len();
            let lead = parts[0];
            if lead.is_empty() {
                c.floating.push(k);
            } else {
                c.longest_lead = c.longest_lead.max(lead.len());
                c.by_lead.entry(lead.to_string()).or_default().push(k);
            }
            c.templates.push(Template { re, out, must });
        }
        c
    }
    pub fn len(&self) -> usize {
        self.exact.len() + self.templates.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn has(&self, en: &str) -> bool {
        self.exact.contains_key(en) || self.templates.iter().any(|t| t.re.is_match(en))
    }
    fn render(&self, out: &[Piece], holes: &[String]) -> String {
        let mut s = String::new();
        for p in out {
            match p {
                Piece::Text(t) => s.push_str(t),
                Piece::Hole(n) => s.push_str(&self.hole(holes.get(*n).map(String::as_str).unwrap_or(""))),
                Piece::Plural(n, forms) => {
                    let num = holes.get(*n).map(|h| number_in(h)).unwrap_or(0);
                    s.push_str(&forms[self.plural(num)]);
                }
            }
        }
        s
    }
    /// What fills a hole: translated when it is on the list; numbers written the local way.
    fn hole(&self, h: &str) -> String {
        if let Some(out) = self.exact.get(h) {
            return self.render(out, &[]);
        }
        if let Some(n) = self.local_number(h) {
            return n;
        }
        // **bold** text inside a hole
        if let Some(inner) = h.strip_prefix("**").and_then(|x| x.strip_suffix("**")) {
            if let Some(out) = self.exact.get(inner) {
                return format!("**{}**", self.render(out, &[]));
            }
        }
        // a whole sentence or a name with a mark: the list may have it as a line of its own
        if let Some(t) = self.one(h) {
            return t;
        }
        // an amount like "**1,840** 🪙": write each number in it the local way
        h.split(' ')
            .map(|w| {
                let inner = w.trim_start_matches("**").trim_end_matches("**");
                match self.local_number(inner) {
                    Some(n) if !inner.is_empty() => w.replace(inner, &n),
                    _ => w.to_string(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn local_number(&self, h: &str) -> Option<String> {
        static NUM: OnceLock<Regex> = OnceLock::new();
        let re = NUM.get_or_init(|| Regex::new(r"^(-?\d{1,3}(?:,\d{3})+|-?\d+)(\.\d+)?$").unwrap());
        let m = re.captures(h)?;
        let whole = m.get(1)?.as_str();
        let frac = m.get(2).map(|f| f.as_str()).unwrap_or("");
        match self.code.as_str() {
            "pl" | "fr" | "de" | "es" | "pt-BR" => {
                let sep = if self.code == "de" || self.code == "pt-BR" || self.code == "es" { "." } else { "\u{a0}" };
                Some(format!("{}{}", whole.replace(',', sep), frac.replace('.', ",")))
            }
            _ => Some(h.to_string()),
        }
    }
    fn plural(&self, n: i64) -> usize {
        let n = n.abs();
        match self.code.as_str() {
            "pl" => {
                if n == 1 {
                    0
                } else if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) {
                    1
                } else {
                    2
                }
            }
            _ => {
                if n == 1 {
                    0
                } else {
                    2
                }
            }
        }
    }
    /// One piece of text (no line breaks): the list's translation, or the English when it isn't there.
    fn one(&self, s: &str) -> Option<String> {
        if let Some(out) = self.exact.get(s) {
            return Some(self.render(out, &[]));
        }
        let try_t = |k: usize| -> Option<String> {
            let t = &self.templates[k];
            let caps = t.re.captures(s)?;
            let holes: Vec<String> =
                caps.iter().skip(1).map(|m| m.map(|m| m.as_str().to_string()).unwrap_or_default()).collect();
            Some(self.render(&t.out, &holes))
        };
        // templates that start with fixed text: look up each start of the line
        let mut ends: Vec<usize> = s.char_indices().map(|(i, _)| i).skip(1).collect();
        ends.push(s.len());
        for &end in ends.iter().rev() {
            if end > self.longest_lead {
                continue;
            }
            if let Some(list) = self.by_lead.get(&s[..end]) {
                for &k in list {
                    if let Some(done) = try_t(k) {
                        return Some(done);
                    }
                }
            }
        }
        for &k in &self.floating {
            if s.contains(&self.templates[k].must) {
                if let Some(done) = try_t(k) {
                    return Some(done);
                }
            }
        }
        // the same text with a mark in front ("-# ", "> ", an emoji) or in bold
        for mark in ["-# ", "> ", "### ", "## ", "# ", "• ", "- "] {
            if let Some(rest) = s.strip_prefix(mark) {
                return self.one(rest).map(|t| format!("{mark}{t}"));
            }
        }
        if let Some(inner) = s.strip_prefix("**").and_then(|x| x.strip_suffix("**")) {
            return self.one(inner).map(|t| format!("**{t}**"));
        }
        if let Some((first, rest)) = s.split_once(' ') {
            if !first.is_empty() && first.chars().all(|ch| !ch.is_alphanumeric() && !"*_`~<[(".contains(ch)) {
                return self.one(rest).map(|t| format!("{first} {t}"));
            }
        }
        None
    }
    /// Text that may run over several lines: each line is translated on its own.
    pub fn text(&self, s: &str) -> String {
        if let Some(t) = self.one(s) {
            return t;
        }
        if !s.contains('\n') {
            return s.to_string();
        }
        s.split('\n').map(|l| self.one(l).unwrap_or_else(|| l.to_string())).collect::<Vec<_>>().join("\n")
    }
    pub fn card(&self, c: &mut Card) {
        if let Some(t) = &mut c.title {
            *t = self.text(t);
        }
        for l in &mut c.lines {
            *l = self.text(l);
        }
        for b in &mut c.buttons {
            b.label = self.text(&b.label);
        }
        if let Some(s) = &mut c.select {
            s.placeholder = self.text(&s.placeholder);
            for o in &mut s.options {
                o.0 = self.text(&o.0);
            }
        }
        if let Some(bar) = &mut c.bar {
            bar.2 = self.text(&bar.2);
        }
    }
    pub fn action(&self, a: &mut Action) {
        match a {
            Action::Send { card, .. }
            | Action::Post { card, .. }
            | Action::Edit { card, .. }
            | Action::EditOrPost { card, .. }
            | Action::FollowUp { card }
            | Action::Reply { card }
            | Action::Update { card }
            | Action::Dm { card, .. } => self.card(card),
            Action::Form { title, fields, .. } => {
                *title = self.text(title);
                for f in fields {
                    f.label = self.text(&f.label);
                    f.desc = f.desc.as_deref().map(|d| self.text(d));
                    f.placeholder = f.placeholder.as_deref().map(|p| self.text(p));
                    if let crate::FieldKind::Select(options) = &mut f.kind {
                        for o in options {
                            o.0 = self.text(&o.0);
                        }
                    }
                    for h in &mut f.hints {
                        *h = self.text(h);
                    }
                }
            }
            _ => {}
        }
    }
}
fn number_in(h: &str) -> i64 {
    let digits: String = h.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or(0)
}

fn catalogs() -> &'static Vec<Catalog> {
    static ALL: OnceLock<Vec<Catalog>> = OnceLock::new();
    ALL.get_or_init(|| LANGUAGES.iter().map(|(code, _, _, list)| Catalog::parse(code, list)).collect())
}
pub fn catalog(code: &str) -> Option<&'static Catalog> {
    catalogs().iter().find(|c| c.code == code)
}
/// Our language code for a Discord locale ("pl", "es-ES", "pt-BR"...).
pub fn from_discord(locale: &str) -> Option<&'static str> {
    LANGUAGES.iter().find(|l| l.2 == locale || locale.starts_with(&format!("{}-", l.0))).map(|l| l.0)
}
/// A command description in every language that has it, for Discord's command list: (Discord locale, text).
pub fn command_text(about: &str) -> Vec<(&'static str, String)> {
    LANGUAGES
        .iter()
        .filter_map(|(code, _, locale, _)| {
            let c = catalog(code)?;
            let t = c.one(about)?;
            (t != about).then_some((*locale, t))
        })
        .collect()
}
/// Translates what the bot is about to send in a server. `member_locale` is the Discord language of the member
/// being answered (for "each member's own language").
pub fn localize(settings: &crate::Settings, guild: &str, member_locale: Option<&str>, actions: &mut [Action]) {
    let pick = settings.text(guild, MODULE, "language").unwrap_or_else(|| "en".into());
    let code = match pick.as_str() {
        "auto" => member_locale.and_then(from_discord),
        "en" => None,
        other => LANGUAGES.iter().find(|l| l.0 == other).map(|l| l.0),
    };
    let Some(c) = code.and_then(catalog) else { return };
    for a in actions {
        c.action(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cat() -> Catalog {
        Catalog::parse(
            "pl",
            "Back\tWróć\nYou only have {}.\tMasz tylko {}.\nYou caught {} fish.\tZłowiono {1} {1|rybę|ryby|ryb}.\n{} wins {}!\t{2} dla {1}!\nLegendary\tLegendarny\nIt was a **{}** fish.\tTo była ryba **{}**.\n",
        )
    }
    #[test]
    fn exact_text_holes_plurals_and_numbers() {
        let c = cat();
        assert_eq!(c.text("Back"), "Wróć");
        assert_eq!(c.text("You only have 1,500."), "Masz tylko 1\u{a0}500.");
        assert_eq!(c.text("You caught 1 fish."), "Złowiono 1 rybę.");
        assert_eq!(c.text("You caught 3 fish."), "Złowiono 3 ryby.");
        assert_eq!(c.text("You caught 12 fish."), "Złowiono 12 ryb.");
        assert_eq!(c.text("You caught 22 fish."), "Złowiono 22 ryby.");
        assert_eq!(c.text("Kai wins 50!"), "50 dla Kai!");
        // what fills a hole is translated too
        assert_eq!(c.text("It was a **Legendary** fish."), "To była ryba **Legendarny**.");
        // marks in front, and lines on their own
        assert_eq!(c.text("-# Back"), "-# Wróć");
        assert_eq!(c.text("↩️ Back"), "↩️ Wróć");
        assert_eq!(c.text("Back\nNot on the list"), "Wróć\nNot on the list");
        assert_eq!(c.text("Not on the list"), "Not on the list");
    }
    #[test]
    fn the_polish_list_reads_cleanly() {
        let (_, _, _, list) = LANGUAGES[0];
        for (n, line) in list.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with("# ") {
                continue;
            }
            let (en, pl) = line.split_once('\t').unwrap_or_else(|| panic!("line {}: no tab: {line}", n + 1));
            assert!(!pl.trim().is_empty(), "line {}: no translation for {en}", n + 1);
            let holes = en.matches("{}").count();
            let used = pl.matches("{}").count();
            let numbered =
                (1..=holes).filter(|k| pl.contains(&format!("{{{k}}}")) || pl.contains(&format!("{{{k}|"))).count();
            assert!(used == holes || numbered >= holes.min(1), "line {}: {holes} holes in {en:?} but {pl:?}", n + 1);
        }
        assert!(!catalog("pl").unwrap().is_empty());
    }
}
#[cfg(test)]
mod list_tests {
    #[test]
    fn replies_with_numbers_and_names_read_in_polish() {
        let c = super::catalog("pl").unwrap();
        assert_eq!(c.text("Added 3 roles and 1 channel."), "Dodano 3 role i 1 kanał.");
        assert_eq!(c.text("Added 5 roles and 22 channels."), "Dodano 5 ról i 22 kanały.");
        assert_eq!(c.text("You only have **1,500** 🪙."), "Masz tylko **1\u{a0}500** 🪙.");
        assert_eq!(c.text("You're on Team 2."), "Jesteś w drużynie 2.");
        assert_eq!(c.text("-# Page 2 of 7"), "-# Strona 2 z 7");
        // a hole that is itself a line on the list
        assert_eq!(c.text("Reached 3 strikes"), "Osiągnięto 3 ostrzeżeń");
    }
    #[test]
    fn discord_gets_polish_command_descriptions() {
        assert_eq!(super::command_text("Spin the slot machine"), vec![("pl", "Zakręć automatem".to_string())]);
        assert!(super::command_text("Something nobody wrote").is_empty());
        assert_eq!(super::from_discord("pl"), Some("pl"));
        assert_eq!(super::from_discord("en-US"), None);
    }
}
