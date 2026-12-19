//! Who may do what, with the same rules as Good Boy 3: an administrator always can; a server can hand a
//! permission to roles of its choosing; otherwise the permission's own default decides.

use crate::{Db, Member};

pub const ADMINISTRATOR: u64 = 1 << 3;
pub const KICK_MEMBERS: u64 = 1 << 1;
pub const BAN_MEMBERS: u64 = 1 << 2;
pub const MANAGE_GUILD: u64 = 1 << 5;
pub const MANAGE_MESSAGES: u64 = 1 << 13;
pub const MODERATE_MEMBERS: u64 = 1 << 40;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Level {
    Everyone,
    /// Moderators. With a Discord permission named, having that permission is what counts.
    Moderator(Option<u64>),
    Admin,
}
/// One thing a server can allow or restrict, such as "moderation.ban".
#[derive(Debug, Clone, Copy)]
pub struct Perm {
    pub key: &'static str,
    pub level: Level,
}

fn is_admin(m: &Member) -> bool {
    m.perms & (ADMINISTRATOR | MANAGE_GUILD) != 0
}
pub fn allowed(db: &Db, guild: &str, member: &Member, perm: Perm) -> bool {
    if member.perms & ADMINISTRATOR != 0 {
        return true;
    }
    let roles = db.get().perm_roles(guild, perm.key).unwrap_or_default();
    if !roles.is_empty() {
        return roles.iter().any(|r| member.roles.contains(r)) || is_admin(member);
    }
    match perm.level {
        Level::Everyone => true,
        Level::Moderator(Some(bit)) => member.perms & bit != 0 || is_admin(member),
        Level::Moderator(None) => {
            is_admin(member) || member.perms & (MODERATE_MEMBERS | KICK_MEMBERS | BAN_MEMBERS | MANAGE_MESSAGES) != 0
        }
        Level::Admin => is_admin(member),
    }
}

/// "You don't have permission for that (`backup.manage`)." in words a member understands: who can do it and
/// where an admin hands it to more roles. Lines that aren't that are left alone (None).
pub fn friendly(line: &str) -> Option<String> {
    static LIST: std::sync::OnceLock<Vec<serde_json::Value>> = std::sync::OnceLock::new();
    let rest = line.strip_prefix("You don't have permission for that (`")?;
    let (key, after) = rest.split_once("`)")?;
    let list =
        LIST.get_or_init(|| serde_json::from_str(include_str!("../assets/permissions.json")).unwrap_or_default());
    let p = list.iter().find(|p| p["key"] == key)?;
    let who = match p["default"].as_str() {
        Some("admin") => "Only admins",
        Some("moderator") => "Only moderators",
        _ => "Only some roles",
    };
    let label = p["label"].as_str().unwrap_or("");
    let what = if label.is_empty() { String::new() } else { format!(" (**{}**)", label.trim_end_matches('.')) };
    Some(format!("{who} can do that here{what}. An admin can give this permission to more roles on the dashboard's **Access** page.{}\n-# Permission: `{key}`", after.trim_start_matches('.')))
}
