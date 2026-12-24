//! The family wallet: one shared pot of coins for married members (the economy and family modules working
//! together). Everyone in a marriage, or in a harem of three or more, can put coins in and take them out.
//!
//! Marriages change, so the wallet follows them. When two married groups join, their wallets are added together.
//! When someone divorces out of a group, they take their fair share (the wallet split by head count), and a member
//! left on their own gets their share back in their own wallet.

use crate::Db;
use gb_data::Store;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

/// Where the wallets are kept (the economy module's own data).
const MODULE: &str = crate::money::MODULE;
/// How many recent moves a wallet remembers.
const LOG: usize = 10;

#[derive(Debug, Clone, PartialEq)]
pub struct FamilyWallet {
    pub id: String,
    pub coins: i64,
    /// Everyone who shares it, by id (sorted).
    pub members: Vec<String>,
    /// Recent moves, newest first: (who, coins in (+) or out (-), when).
    pub log: Vec<(String, i64, i64)>,
}

/// Everyone married to `user`, directly or through a partner (the user included), sorted.
pub fn marriage_group(store: &Store, guild: &str, user: &str) -> Vec<String> {
    let (pairs, _) = store.family_all(guild).unwrap_or_default();
    let mut links: HashMap<&str, Vec<&str>> = HashMap::new();
    for (a, b) in &pairs {
        links.entry(a).or_default().push(b);
        links.entry(b).or_default().push(a);
    }
    let mut seen = BTreeSet::from([user.to_string()]);
    let mut todo = vec![user.to_string()];
    while let Some(x) = todo.pop() {
        for y in links.get(x.as_str()).into_iter().flatten() {
            if seen.insert(y.to_string()) {
                todo.push(y.to_string());
            }
        }
    }
    seen.into_iter().collect()
}

fn get(s: &Store, guild: &str, key: &str) -> Option<Value> {
    s.data_get(guild, MODULE, key).ok().flatten()
}
fn members_of(w: &Value) -> BTreeSet<String> {
    w["members"]
        .as_array()
        .map(|a| a.iter().filter_map(|m| m.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}
fn save(s: &Store, guild: &str, id: &str, w: &Value) -> gb_data::Result<()> {
    s.data_set(guild, MODULE, &format!("famwallet:{id}"), w)?;
    for m in members_of(w) {
        s.data_set(guild, MODULE, &format!("famof:{m}"), &json!(id))?;
    }
    Ok(())
}

/// Brings the wallets in line with who is married to whom now, then gives `user`'s family wallet (None when they
/// are not married). Runs inside the caller's database step.
fn settle(s: &Store, guild: &str, user: &str, now: i64) -> gb_data::Result<Option<FamilyWallet>> {
    let group: BTreeSet<String> = marriage_group(s, guild, user).into_iter().collect();
    // the wallets anyone in the group points to
    let mut ids: Vec<String> =
        group.iter().filter_map(|m| get(s, guild, &format!("famof:{m}"))?.as_str().map(str::to_string)).collect();
    ids.sort();
    ids.dedup();
    let mut kept: Option<(String, Value)> = None;
    for id in ids {
        let Some(mut w) = get(s, guild, &format!("famwallet:{id}")) else { continue };
        let all = members_of(&w);
        // people who left this group take their share with them, in a wallet of their own
        let gone: BTreeSet<String> = all.difference(&group).cloned().collect();
        if !gone.is_empty() && !all.is_empty() {
            let coins = w["coins"].as_i64().unwrap_or(0);
            let share = coins * gone.len() as i64 / all.len() as i64;
            let split_id = format!("{id}-{now}");
            let split = json!({ "coins": share, "members": gone, "log": [] });
            save(s, guild, &split_id, &split)?;
            w["coins"] = json!(coins - share);
            w["members"] = json!(all.intersection(&group).cloned().collect::<Vec<_>>());
        }
        match &mut kept {
            None => kept = Some((id, w)),
            Some((_, first)) => {
                // two married groups joined: one wallet with both their coins
                first["coins"] = json!(first["coins"].as_i64().unwrap_or(0) + w["coins"].as_i64().unwrap_or(0));
                let mut log: Vec<Value> = first["log"].as_array().cloned().unwrap_or_default();
                log.extend(w["log"].as_array().cloned().unwrap_or_default());
                log.sort_by_key(|l| std::cmp::Reverse(l[2].as_i64().unwrap_or(0)));
                log.truncate(LOG);
                first["log"] = json!(log);
                s.data_delete(guild, MODULE, &format!("famwallet:{id}"))?;
            }
        }
    }
    if group.len() < 2 {
        // nobody to share with: whatever is left of a wallet goes back to its last member
        if let Some((id, w)) = kept {
            let coins = w["coins"].as_i64().unwrap_or(0);
            if coins > 0 {
                s.credit(guild, user, coins, "family wallet (divorced)")?;
            }
            s.data_delete(guild, MODULE, &format!("famwallet:{id}"))?;
        }
        s.data_delete(guild, MODULE, &format!("famof:{user}"))?;
        return Ok(None);
    }
    let (id, mut w) = kept.unwrap_or_else(|| {
        (group.iter().next().cloned().unwrap_or_default(), json!({ "coins": 0, "members": [], "log": [] }))
    });
    w["members"] = json!(group.iter().cloned().collect::<Vec<_>>());
    save(s, guild, &id, &w)?;
    Ok(Some(read(&id, &w)))
}
fn read(id: &str, w: &Value) -> FamilyWallet {
    FamilyWallet {
        id: id.to_string(),
        coins: w["coins"].as_i64().unwrap_or(0),
        members: members_of(w).into_iter().collect(),
        log: w["log"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|l| {
                        (
                            l[0].as_str().unwrap_or("").to_string(),
                            l[1].as_i64().unwrap_or(0),
                            l[2].as_i64().unwrap_or(0),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// `user`'s family wallet, up to date with who is married to whom (None: not married).
pub fn wallet(db: &Db, guild: &str, user: &str, now: i64) -> Option<FamilyWallet> {
    db.get().batch(|s| settle(s, guild, user, now)).ok().flatten()
}

/// Why a move could not happen.
#[derive(Debug, Clone, PartialEq)]
pub enum No {
    NotMarried,
    /// Only this many coins there (in the wallet you take from).
    Short(i64),
    Failed,
}

/// Moves coins between `user`'s own wallet and the family wallet: positive puts coins in, negative takes them out.
pub fn put(db: &Db, guild: &str, user: &str, coins: i64, now: i64) -> Result<FamilyWallet, No> {
    let done = db.get().batch(|s| {
        let Some(fw) = settle(s, guild, user, now)? else { return Ok(Err(No::NotMarried)) };
        if coins > 0 {
            if let Err(gb_data::Short::Only(have)) = s.debit(guild, user, coins, "into the family wallet")? {
                return Ok(Err(No::Short(have)));
            }
        } else if -coins > fw.coins {
            return Ok(Err(No::Short(fw.coins)));
        } else {
            s.credit(guild, user, -coins, "out of the family wallet")?;
        }
        let key = format!("famwallet:{}", fw.id);
        let mut w = get(s, guild, &key).unwrap_or_else(|| json!({ "coins": 0, "members": fw.members, "log": [] }));
        w["coins"] = json!(fw.coins + coins);
        let mut log: Vec<Value> = w["log"].as_array().cloned().unwrap_or_default();
        log.insert(0, json!([user, coins, now]));
        log.truncate(LOG);
        w["log"] = json!(log);
        s.data_set(guild, MODULE, &key, &w)?;
        Ok(Ok(read(&fw.id, &w)))
    });
    match done {
        Ok(r) => r,
        Err(_) => Err(No::Failed),
    }
}
