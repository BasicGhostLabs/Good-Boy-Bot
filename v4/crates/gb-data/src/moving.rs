//! Moving one server's data to another Good Boy (from a shared bot to a bot of the server's own).
//!
//! Every table that keeps something per server (it has a `guild_id` column) is copied for that one server, plus its
//! row in `guilds`. Nothing about other servers, and nothing personal that belongs to a member rather than a server
//! (an Eclipse ID profile), goes with it. Tables are found by looking, not from a list, so a table a later version
//! adds moves too. On the other side only the columns both databases have are filled, and numbered row ids are left
//! kept where they are free (other data may point at them).

use crate::{Result, Store};
use rusqlite::types::{Value as Sql, ValueRef};
use serde_json::{json, Map, Value};

/// The package's own version.
pub const VERSION: i64 = 1;
/// Kept on the old bot only (what went wrong there, and which servers left).
const SKIP: &[&str] = &["logs", "v4_left"];

/// A table's columns: (name, is the numbered row id).
fn columns(s: &Store, table: &str) -> Result<Vec<(String, bool)>> {
    let mut st = s.conn().prepare(&format!("PRAGMA table_info(\"{}\")", table.replace('"', "")))?;
    let rows: Vec<(String, String, i64)> = st
        .query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(5)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let pks = rows.iter().filter(|r| r.2 > 0).count();
    Ok(rows
        .into_iter()
        .map(|(name, kind, pk)| {
            let rowid = pk > 0 && pks == 1 && kind.eq_ignore_ascii_case("INTEGER");
            (name, rowid)
        })
        .collect())
}
/// The tables that keep something per server.
fn server_tables(s: &Store) -> Result<Vec<String>> {
    let mut st = s
        .conn()
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?;
    let names: Vec<String> = st.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    let mut out = Vec::new();
    for n in names {
        if SKIP.contains(&n.as_str()) {
            continue;
        }
        if columns(s, &n)?.iter().any(|(c, _)| c == "guild_id") {
            out.push(n);
        }
    }
    Ok(out)
}
fn to_json(v: ValueRef) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
        ValueRef::Blob(b) => json!({ "hex": b.iter().map(|x| format!("{x:02x}")).collect::<String>() }),
    }
}
fn to_sql(v: &Value) -> Sql {
    match v {
        Value::Null => Sql::Null,
        Value::Bool(b) => Sql::Integer(*b as i64),
        Value::Number(n) => n.as_i64().map(Sql::Integer).unwrap_or_else(|| Sql::Real(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => Sql::Text(s.clone()),
        Value::Object(o) => match o.get("hex").and_then(Value::as_str) {
            Some(h) => Sql::Blob(
                (0..h.len() / 2).filter_map(|i| u8::from_str_radix(h.get(i * 2..i * 2 + 2)?, 16).ok()).collect(),
            ),
            None => Sql::Text(v.to_string()),
        },
        Value::Array(_) => Sql::Text(v.to_string()),
    }
}
fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', ""))
}

/// What was moved in: rows per table.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Moved {
    pub tables: usize,
    pub rows: usize,
}

impl Store {
    /// Everything this database keeps for one server, as one package.
    pub fn export_server(&self, guild: &str, at: i64) -> Result<Value> {
        let mut tables = Map::new();
        let mut each = |table: &str, filter: &str| -> Result<()> {
            let cols = columns(self, table)?;
            let names: Vec<&str> = cols.iter().map(|c| c.0.as_str()).collect();
            let mut st = self.conn().prepare(&format!(
                "SELECT {} FROM {} WHERE {filter} = ?",
                names.iter().map(|n| quote(n)).collect::<Vec<_>>().join(", "),
                quote(table)
            ))?;
            let rows: Vec<Value> = st
                .query_map([guild], |r| {
                    Ok(Value::Array(
                        (0..names.len()).map(|i| r.get_ref(i).map(to_json).unwrap_or(Value::Null)).collect(),
                    ))
                })?
                .collect::<std::result::Result<_, _>>()?;
            if !rows.is_empty() {
                tables.insert(table.to_string(), json!({ "cols": names, "rows": rows }));
            }
            Ok(())
        };
        each("guilds", "id")?;
        for t in server_tables(self)? {
            each(&t, "guild_id")?;
        }
        Ok(json!({ "goodboy_move": VERSION, "guild": guild, "at": at, "tables": tables }))
    }

    /// Puts a package's server data in, in place of whatever this database had for that server. All or nothing.
    pub fn import_server(&self, guild: &str, package: &Value) -> std::result::Result<Moved, String> {
        if package["goodboy_move"].as_i64() != Some(VERSION) {
            return Err(
                "That isn't a Good Boy server move, or it was made by a newer Good Boy. Update this bot first.".into(),
            );
        }
        if package["guild"].as_str() != Some(guild) {
            return Err("That code belongs to a different server. Use it in the server it was made in.".into());
        }
        let tables = package["tables"].as_object().cloned().unwrap_or_default();
        self.batch(|s| {
            let mut moved = Moved::default();
            let here = server_tables(s)?;
            for t in &here {
                s.conn().execute(&format!("DELETE FROM {} WHERE guild_id = ?", quote(t)), [guild])?;
            }
            s.conn().execute("DELETE FROM v4_left WHERE guild_id = ?", [guild]).ok();
            for (table, body) in &tables {
                let is_guilds = table == "guilds";
                if !is_guilds && !here.contains(table) {
                    continue;
                } // a table this version doesn't have
                let mine = columns(s, table)?;
                let cols: Vec<String> = body["cols"]
                    .as_array()
                    .map(|c| c.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                    .unwrap_or_default();
                // the columns both sides have; a numbered row id is kept when it's free here (other data may point
                // at it), and the new database numbers the row itself when another server already has that number
                let both: Vec<(usize, &str, bool)> = cols
                    .iter()
                    .enumerate()
                    .filter_map(|(i, c)| mine.iter().find(|m| &m.0 == c).map(|m| (i, m.0.as_str(), m.1)))
                    .collect();
                if both.is_empty() {
                    continue;
                }
                let insert = |with_id: bool| {
                    let k: Vec<&(usize, &str, bool)> = both.iter().filter(|b| with_id || !b.2).collect();
                    (
                        format!(
                            "INSERT {}INTO {} ({}) VALUES ({})",
                            if is_guilds { "OR REPLACE " } else { "" },
                            quote(table),
                            k.iter().map(|b| quote(b.1)).collect::<Vec<_>>().join(", "),
                            vec!["?"; k.len()].join(", ")
                        ),
                        k.iter().map(|b| b.0).collect::<Vec<usize>>(),
                    )
                };
                let (with_sql, with_idx) = insert(true);
                let (without_sql, without_idx) = insert(false);
                let has_id = both.iter().any(|b| b.2);
                let gcol = cols.iter().position(|c| c == if is_guilds { "id" } else { "guild_id" });
                for row in body["rows"].as_array().into_iter().flatten() {
                    let Some(row) = row.as_array() else { continue };
                    // a row for another server is never written, whatever the package says
                    if gcol.and_then(|g| row.get(g)).and_then(Value::as_str) != Some(guild) {
                        continue;
                    }
                    let vals = |idx: &[usize]| -> Vec<Sql> {
                        idx.iter().map(|i| row.get(*i).map(to_sql).unwrap_or(Sql::Null)).collect()
                    };
                    let first = s.conn().execute(&with_sql, rusqlite::params_from_iter(vals(&with_idx)));
                    match first {
                        Ok(_) => {}
                        Err(rusqlite::Error::SqliteFailure(e, _))
                            if has_id && e.code == rusqlite::ErrorCode::ConstraintViolation =>
                        {
                            s.conn().execute(&without_sql, rusqlite::params_from_iter(vals(&without_idx)))?;
                        }
                        Err(e) => return Err(e.into()),
                    }
                    moved.rows += 1;
                }
                moved.tables += 1;
            }
            Ok(moved)
        })
        .map_err(|e| format!("The data could not be saved: {e}"))
    }

    /// Deletes everything this database keeps for one server (after it moved to its own bot). Gives the rows removed.
    pub fn forget_server(&self, guild: &str) -> Result<usize> {
        self.batch(|s| {
            let mut n = 0;
            for t in server_tables(s)? {
                n += s.conn().execute(&format!("DELETE FROM {} WHERE guild_id = ?", quote(&t)), [guild])?;
            }
            n += s.conn().execute("DELETE FROM guilds WHERE id = ?", [guild])?;
            Ok(n)
        })
    }
}
