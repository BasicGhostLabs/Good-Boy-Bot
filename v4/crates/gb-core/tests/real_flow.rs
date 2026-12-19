//! Every command, reached the way a member reaches it in Discord: the command (or its group's menu, then the part),
//! nothing typed, then the popup filled in and sent. Nothing may crash, answer nothing, or say something went wrong.
//! GB_REAL_DB=<folder with eclipse.db> runs it on a copy of a real bot's data (every server in it, as it is set up).
use gb_core::bot::Takes;
use gb_core::event::FieldKind;
use gb_core::{Action, Bot, ButtonEvent, CommandEvent, FormEvent, Member, Place};
use gb_data::Store;
use std::collections::BTreeMap;

const CH: &str = "800000000000000001";
const AT: i64 = 1_800_000_000_000;

fn fill(kind: &FieldKind, id: &str, opts: &[gb_core::bot::Opt]) -> String {
    match kind {
        FieldKind::Select(list) => list[0].1.clone(),
        FieldKind::Channel(k) if k == &vec![4] => "800000000000000009".into(),
        FieldKind::Channel(_) => CH.into(),
        FieldKind::Role { .. } => "600000000000000003".into(),
        FieldKind::User { .. } => "900000000000000002".into(),
        FieldKind::Files { .. } => "0".into(),
        FieldKind::Text => match opts.iter().find(|o| o.name == id).map(|o| o.takes) {
            Some(Takes::Whole { min, max }) => (min.max(1)).min(max).to_string(),
            _ => "hello there 10m".into(),
        },
    }
}

fn text(a: &Action) -> String {
    format!("{a:?}")
}

fn bad(out: &[Action]) -> Option<String> {
    let Some(first) = out.first() else { return Some("answered nothing".into()) };
    let t = text(first);
    for word in ["went wrong", "does not have", "not in this version", "Nothing is in that group"] {
        if t.contains(word) {
            return Some(t.chars().take(240).collect());
        }
    }
    None
}

/// Follows one command through its menu and popup. Returns what went wrong, if anything.
fn run(bot: &Bot, guild: &str, who: &Member, name: &str, sub: Option<&str>) -> Option<String> {
    let names = |_: &str| None;
    let mut roll = |lo: i64, _: i64| lo;
    let place = Place::channel(CH);
    // reach it: its group's menu when it is folded, else the command itself (with its part, as Discord sends it)
    let mut out = match gb_core::folds::group_of(name) {
        Some(group) => bot.on_command(
            &CommandEvent {
                guild: guild.into(),
                place: place.clone(),
                member: who.clone(),
                name: group.into(),
                sub: gb_core::folds::sub_for(name, sub),
                at_ms: AT,
                ..Default::default()
            },
            &names,
            &mut roll,
        ),
        None => bot.on_command(
            &CommandEvent {
                guild: guild.into(),
                place: place.clone(),
                member: who.clone(),
                name: name.into(),
                sub: sub.map(str::to_string),
                at_ms: AT,
                ..Default::default()
            },
            &names,
            &mut roll,
        ),
    };
    if let Some(why) = bad(&out) {
        return Some(why);
    }
    // a popup: fill every box in and send it (a long one comes in parts, each opened with Continue)
    for _ in 0..6 {
        let Some(Action::Form { id, fields, .. }) = out.first().cloned() else { break };
        let spec = gb_core::bot::commands().find(|c| c.name == name).unwrap();
        let opts = gb_core::forms::leaf_options(spec, sub);
        let values: BTreeMap<String, String> =
            fields.iter().map(|f| (f.id.clone(), fill(&f.kind, &f.id, opts))).collect();
        let members = vec![Member { id: "900000000000000002".into(), name: "Kai".into(), ..Default::default() }];
        out = bot.on_form(
            &FormEvent {
                guild: guild.into(),
                place: place.clone(),
                member: who.clone(),
                id,
                values,
                members,
                files: Default::default(),
                at_ms: AT,
            },
            &names,
            &mut roll,
        );
        if let Some(why) = bad(&out) {
            return Some(format!("after its popup: {why}"));
        }
        // "Continue (part 2 of 3)"
        if let Some(Action::Reply { card }) = out.first() {
            if let Some(b) = card.buttons.iter().find(|b| b.id.starts_with("gbc:o:")) {
                out = bot.on_button(
                    &ButtonEvent {
                        guild: guild.into(),
                        place: place.clone(),
                        member: who.clone(),
                        id: b.id.clone(),
                        message: String::new(),
                        values: vec![],
                        at_ms: AT,
                    },
                    &names,
                    &mut roll,
                );
            }
        }
    }
    None
}

#[test]
fn every_command_the_way_members_reach_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (bot, guilds): (Bot, Vec<String>) = match std::env::var("GB_REAL_DB") {
        Ok(dir) => {
            for f in ["eclipse.db", "eclipse.db-wal", "eclipse.db-shm"] {
                let _ = std::fs::copy(std::path::Path::new(&dir).join(f), tmp.path().join(f));
            }
            let bot = Bot::new(Store::open(tmp.path().join("eclipse.db")).unwrap());
            let guilds = bot.db.get().guilds().unwrap().into_iter().map(|g| g.id).collect();
            (bot, guilds)
        }
        Err(_) => {
            let bot = Bot::new(Store::create(tmp.path().join("eclipse.db")).unwrap());
            bot.on_server("700000000000000001", "Ghost Town");
            for m in gb_core::bot::MODULES {
                let _ = bot.set_module("700000000000000001", m.id, true, AT);
            }
            (bot, vec!["700000000000000001".to_string()])
        }
    };
    let admin = Member {
        id: "900000000000000001".into(),
        name: "Owner".into(),
        perms: 8 | 0x20 | 0x2 | 0x4 | 0x10000000000,
        ..Default::default()
    };
    let mut report = Vec::new();
    for guild in &guilds {
        for spec in gb_core::bot::commands() {
            let subs: Vec<Option<&str>> =
                if spec.subs.is_empty() { vec![None] } else { spec.subs.iter().map(|s| Some(s.name)).collect() };
            for sub in subs {
                let r =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&bot, guild, &admin, spec.name, sub)));
                let what = format!("{guild} /{}{}", spec.name, sub.map(|s| format!(" {s}")).unwrap_or_default());
                match r {
                    Err(_) => report.push(format!("PANIC {what}")),
                    Ok(Some(why)) if !why.contains("turned off") => report.push(format!("BAD {what} :: {why}")),
                    _ => {}
                }
            }
        }
    }
    assert!(report.is_empty(), "{} problems:\n{}", report.len(), report.join("\n"));
}
