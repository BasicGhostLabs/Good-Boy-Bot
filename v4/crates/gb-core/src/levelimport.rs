//! Bringing levels over from another bot: MEE6 (read from its public leaderboard) or a file exported from any
//! bot (Lurkr, Arcane, Amari and others), as JSON or CSV. Only total XP is taken; Good Boy's level rule is the same
//! as MEE6's, so a MEE6 level stays the same level here.

use crate::levels;
use crate::{Action, Area, Card, Db, Field, FieldKind};
use gb_data::{level_of, xp_for_level};
use serde_json::Value;

/// The most members one import takes.
pub const MOST_ROWS: usize = 200_000;
/// The biggest file read (10 MB).
pub const MOST_BYTES: u64 = 10_000_000;
/// The most MEE6 pages read (1,000 members each).
pub const MEE6_PAGES: usize = 200;

/// One member's XP from the other bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub xp: i64,
}

/// The MEE6 leaderboard page `page` (from 0) for a server.
pub fn mee6_url(guild: &str, page: usize) -> String {
    format!("https://mee6.xyz/api/plugins/levels/leaderboard/{guild}?page={page}&limit=1000")
}

/// The popup `/xp import` opens.
pub fn form() -> Action {
    let pick =
        |items: &[(&str, &str)]| FieldKind::Select(items.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect());
    Action::Form {
        id: "lvimport".into(),
        title: "Bring levels from another bot".into(),
        fields: vec![
            Field {
                id: "source".into(),
                label: "Where from".into(),
                kind: pick(&[("MEE6 (read for you)", "mee6"), ("A file from another bot", "file")]),
                required: true,
                value: Some("mee6".into()),
                hints: vec![
                    "Its leaderboard must be public on MEE6's dashboard.".into(),
                    "Lurkr, Arcane, Amari or any bot's export (JSON or CSV).".into(),
                ],
                ..Default::default()
            },
            Field {
                id: "mode".into(),
                label: "If a member already has XP here".into(),
                kind: pick(&[("Keep whichever is higher", "higher"), ("Use the imported XP", "replace")]),
                required: true,
                value: Some("higher".into()),
                ..Default::default()
            },
            Field {
                id: "file".into(),
                label: "Export file (only for a file import)".into(),
                desc: Some("The .json or .csv file the other bot gave you, up to 10 MB.".into()),
                kind: FieldKind::Files { most: 1 },
                ..Default::default()
            },
        ],
    }
}

fn whole(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().replace(',', "").parse::<f64>().ok().map(|f| f as i64)))
}
fn snowflake(v: &Value) -> Option<String> {
    let s = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        Value::Object(o) => return o.get("id").and_then(snowflake),
        _ => return None,
    };
    (s.len() >= 15 && s.len() <= 21 && s.bytes().all(|c| c.is_ascii_digit())).then_some(s)
}
const ID_KEYS: &[&str] = &[
    "id",
    "user_id",
    "userid",
    "userId",
    "userID",
    "discord_id",
    "discordId",
    "member_id",
    "memberId",
    "user",
    "member",
];
const XP_KEYS: &[&str] = &["xp", "totalXp", "total_xp", "totalXP", "experience", "exp", "points", "score"];
const LEVEL_KEYS: &[&str] = &["level", "lvl"];

fn row_of(o: &serde_json::Map<String, Value>) -> Option<Row> {
    let id = ID_KEYS.iter().find_map(|k| o.get(*k).and_then(snowflake))?;
    // MEE6 also gives [into level, level needs, total]
    let total = o.get("detailed_xp").and_then(|d| d.get(2)).and_then(whole);
    let xp = total.or_else(|| XP_KEYS.iter().find_map(|k| o.get(*k).and_then(whole))).or_else(|| {
        LEVEL_KEYS.iter().find_map(|k| o.get(*k).and_then(whole)).map(|l| xp_for_level(l.clamp(0, 1000) as u32))
    })?;
    Some(Row { id, xp: xp.clamp(0, 100_000_000) })
}

/// Reads an export: MEE6's `{"players":[…]}`, a JSON list (or an object holding one, or keyed by member id), or a
/// CSV/TSV with a header row. Members with no XP are left out.
pub fn parse(text: &str) -> Result<Vec<Row>, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Err("That file is empty.".into());
    }
    let rows = if text.starts_with('{') || text.starts_with('[') {
        let v: Value =
            serde_json::from_str(text).map_err(|_| "That file looks like JSON but could not be read.".to_string())?;
        from_json(&v)
    } else {
        from_csv(text)?
    };
    let mut rows: Vec<Row> = rows.into_iter().filter(|r| r.xp > 0).collect();
    // the same member twice: keep the higher
    rows.sort_by(|a, b| a.id.cmp(&b.id).then(b.xp.cmp(&a.xp)));
    rows.dedup_by(|a, b| a.id == b.id);
    rows.truncate(MOST_ROWS);
    Ok(rows)
}
fn from_json(v: &Value) -> Vec<Row> {
    let list =
        |v: &Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_object().and_then(row_of)).collect::<Vec<_>>());
    if let Some(rows) = list(v) {
        return rows;
    }
    let Some(o) = v.as_object() else { return Vec::new() };
    for k in ["players", "levels", "leaderboard", "data", "users", "members", "rows", "entries"] {
        if let Some(inner) = o.get(k) {
            if let Some(rows) = list(inner) {
                return rows;
            }
            if inner.is_object() {
                return from_json(inner);
            }
        }
    }
    // keyed by member id: {"1234…": {"xp": 10}} or {"1234…": 10}
    o.iter()
        .filter_map(|(k, x)| {
            let id = snowflake(&Value::String(k.clone()))?;
            let xp = match x {
                Value::Object(m) => {
                    row_of(&{
                        let mut m = m.clone();
                        m.insert("id".into(), Value::String(id.clone()));
                        m
                    })?
                    .xp
                }
                other => whole(other)?,
            };
            Some(Row { id, xp })
        })
        .collect()
}
fn from_csv(text: &str) -> Result<Vec<Row>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let head = lines.next().unwrap_or("");
    let sep = [',', ';', '\t'].into_iter().max_by_key(|c| head.matches(*c).count()).unwrap_or(',');
    let cells = |l: &str| l.split(sep).map(|c| c.trim().trim_matches('"').to_string()).collect::<Vec<_>>();
    let names: Vec<String> = cells(head).iter().map(|c| c.to_ascii_lowercase().replace([' ', '-'], "_")).collect();
    let find = |keys: &[&str]| {
        keys.iter().find_map(|k| {
            let k = k.to_ascii_lowercase();
            names.iter().position(|n| *n == k)
        })
    };
    let id = find(ID_KEYS).ok_or("I could not find a member id column in that file (for example \"user_id\").")?;
    let (xp, lvl) = (find(XP_KEYS), find(LEVEL_KEYS));
    if xp.is_none() && lvl.is_none() {
        return Err("I could not find an XP or level column in that file.".into());
    }
    Ok(lines
        .filter_map(|l| {
            let c = cells(l);
            let mut o = serde_json::Map::new();
            o.insert("id".into(), Value::String(c.get(id)?.clone()));
            if let Some(x) = xp.and_then(|i| c.get(i)) {
                o.insert("xp".into(), Value::String(x.clone()));
            }
            if let Some(x) = lvl.and_then(|i| c.get(i)) {
                o.insert("level".into(), Value::String(x.clone()));
            }
            row_of(&o)
        })
        .collect())
}

/// Saves the imported XP. `replace`: the import wins; otherwise each member keeps whichever is higher.
/// Returns (members changed, members left as they were).
pub fn apply(db: &Db, guild: &str, rows: &[Row], replace: bool) -> (usize, usize) {
    let (mut changed, mut kept) = (0, 0);
    for r in rows {
        let mut did = false;
        levels::grant(db, guild, &r.id, |rec| {
            let old = rec.get("xp").and_then(whole).unwrap_or(0);
            if old == r.xp || (!replace && old > r.xp) {
                return None;
            }
            did = true;
            Some(r.xp - old)
        });
        if did {
            changed += 1
        } else {
            kept += 1
        }
    }
    (changed, kept)
}

/// The answer once the import is done (or could not be done).
pub fn card(db: &Db, guild: &str, from: &str, got: Result<Vec<Row>, String>, replace: bool) -> Card {
    let card = Card::new(Area::General).title(format!("Levels from {from}"));
    let rows = match got {
        Ok(r) if r.is_empty() => return card.line("No members with XP were found, so nothing changed."),
        Ok(r) => r,
        Err(why) => return card.line(why),
    };
    let (changed, kept) = apply(db, guild, &rows, replace);
    let top = rows
        .iter()
        .max_by_key(|r| r.xp)
        .map(|r| format!("\nHighest: <@{}> at level **{}**.", r.id, level_of(r.xp).level))
        .unwrap_or_default();
    card.line(format!(
        "✅ Read **{}** members. **{changed}** updated, **{kept}** already had {} XP here.{top}",
        rows.len(),
        if replace { "the same" } else { "as much or more" }
    ))
    .line("-# Level roles are given the next time each member levels up. Check anyone with `/rank`.")
}

/// Only a file Discord itself holds may be read.
pub fn from_discord(url: &str) -> bool {
    (url.starts_with("https://cdn.discordapp.com/") || url.starts_with("https://media.discordapp.net/"))
        && url.len() <= 2000
        && !url.contains(char::is_whitespace)
}

/// What the popup asked for: the lookup to run, or why it can't.
pub fn chosen(ev: &crate::FormEvent) -> Action {
    let no = |t: &str| Action::Reply { card: Card::new(Area::General).line(t).private() };
    let replace = ev.values.get("mode").map(String::as_str) == Some("replace");
    let file = ev.files.get("file").and_then(|f| f.first()).cloned();
    if ev.values.get("source").map(String::as_str) != Some("file") {
        return Action::Fetch(Box::new(crate::integrations::Fetch::LevelsImport { file: None, replace }));
    }
    let Some((name, url, size)) = file else { return no("Add the export file, or pick MEE6.") };
    if !from_discord(&url) {
        return no("That file did not come from Discord, so it was not read.");
    }
    if size > MOST_BYTES {
        return no("That file is too big. The most is 10 MB.");
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "json" | "csv" | "tsv" | "txt") {
        return no("Use the .json or .csv file the other bot gave you.");
    }
    Action::Fetch(Box::new(crate::integrations::Fetch::LevelsImport { file: Some((name, url, size)), replace }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "123456789012345678";
    const B: &str = "223456789012345678";

    #[test]
    fn mee6_pages() {
        let page = format!(
            r#"{{"players":[{{"id":"{A}","xp":5000,"level":9,"detailed_xp":[10,20,5100]}},{{"id":"{B}","xp":700,"level":3}}]}}"#
        );
        assert_eq!(parse(&page).unwrap(), vec![Row { id: A.into(), xp: 5100 }, Row { id: B.into(), xp: 700 }]);
        assert!(parse(r#"{"players":[]}"#).unwrap().is_empty());
    }
    #[test]
    fn other_bots_json() {
        let list = format!(r#"[{{"user_id":"{A}","totalXp":"1,200"}},{{"user":{{"id":"{B}"}},"level":2}}]"#);
        assert_eq!(
            parse(&list).unwrap(),
            vec![Row { id: A.into(), xp: 1200 }, Row { id: B.into(), xp: xp_for_level(2) }]
        );
        let keyed = format!(r#"{{"levels":{{"{A}":{{"xp":50}},"{B}":9}}}}"#);
        assert_eq!(parse(&keyed).unwrap(), vec![Row { id: A.into(), xp: 50 }, Row { id: B.into(), xp: 9 }]);
    }
    #[test]
    fn csv_files() {
        let csv = format!("\u{feff}User ID;Name;XP\n{A};pup;300\n{B};cat;0\nnot-an-id;x;5\n");
        assert_eq!(parse(&csv).unwrap(), vec![Row { id: A.into(), xp: 300 }]);
        assert!(parse("name,score_of_doom\nx,1").unwrap_err().contains("member id"));
        assert!(parse(&format!("id,name\n{A},x")).unwrap_err().contains("XP or level"));
    }
    #[test]
    fn levels_match_mee6() {
        assert_eq!(xp_for_level(1), 100);
        assert_eq!(xp_for_level(2), 255);
        assert_eq!(level_of(xp_for_level(30)).level, 30);
    }
}
