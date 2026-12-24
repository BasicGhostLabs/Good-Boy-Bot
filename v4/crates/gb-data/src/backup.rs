//! Good Boy 3's server backups table (`backup_snapshots`): the layout as JSON, the last 10 per server.

use crate::{Result, Store};
use rusqlite::{params, OptionalExtension};

pub const MIGRATIONS: &[(i64, &str)] = &[(1, "CREATE TABLE IF NOT EXISTS backup_snapshots (id INTEGER PRIMARY KEY AUTOINCREMENT, guild_id TEXT NOT NULL, created_at INTEGER NOT NULL, by TEXT, data TEXT NOT NULL,
    roles INTEGER NOT NULL DEFAULT 0, channels INTEGER NOT NULL DEFAULT 0, size INTEGER NOT NULL DEFAULT 0);
    CREATE INDEX IF NOT EXISTS backup_snapshots_guild ON backup_snapshots (guild_id, id);"),
    (2, "CREATE TABLE IF NOT EXISTS backup_messages (guild_id TEXT NOT NULL, channel_id TEXT NOT NULL, message_id TEXT NOT NULL, author_id TEXT NOT NULL,
        author_name TEXT NOT NULL DEFAULT '', avatar TEXT, content TEXT NOT NULL DEFAULT '', files TEXT NOT NULL DEFAULT '[]', at INTEGER NOT NULL,
        PRIMARY KEY (guild_id, message_id));
    CREATE INDEX IF NOT EXISTS backup_messages_channel ON backup_messages (guild_id, channel_id, at);")];
pub const KEEP: i64 = 10;

/// One saved backup: (id, when, who, roles, channels).
pub type BackupRow = (i64, i64, Option<String>, i64, i64);

impl Store {
    /// Saves a backup and keeps only the newest ten. Gives its number.
    pub fn backup_save(&self, guild: &str, at: i64, by: &str, data: &str, roles: i64, channels: i64) -> Result<i64> {
        self.batch(|s| {
            s.conn().execute("INSERT INTO backup_snapshots (guild_id, created_at, by, data, roles, channels, size) VALUES (?, ?, ?, ?, ?, ?, ?)", params![guild, at, by, data, roles, channels, data.len() as i64])?;
            let id = s.conn().last_insert_rowid();
            s.conn().execute("DELETE FROM backup_snapshots WHERE guild_id = ?1 AND id NOT IN (SELECT id FROM backup_snapshots WHERE guild_id = ?1 ORDER BY id DESC LIMIT ?2)", params![guild, KEEP])?;
            Ok(id)
        })
    }
    pub fn backups(&self, guild: &str) -> Result<Vec<BackupRow>> {
        let mut st = self.conn().prepare_cached(
            "SELECT id, created_at, by, roles, channels FROM backup_snapshots WHERE guild_id = ? ORDER BY id DESC",
        )?;
        let rows = st.query_map([guild], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
    /// A backup: (when, its layout as JSON).
    pub fn backup(&self, guild: &str, id: i64) -> Result<Option<(i64, String)>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT created_at, data FROM backup_snapshots WHERE guild_id = ? AND id = ?",
                params![guild, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }
    /// When the last automatic backup was made (0 for never).
    pub fn last_auto_backup(&self, guild: &str) -> Result<i64> {
        Ok(self.conn().query_row(
            "SELECT COALESCE(MAX(created_at), 0) FROM backup_snapshots WHERE guild_id = ? AND by = 'auto'",
            [guild],
            |r| r.get(0),
        )?)
    }
}

/// One saved message, for putting a wiped channel back.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedMessage {
    pub id: String,
    pub channel: String,
    pub author: String,
    pub name: String,
    pub avatar: Option<String>,
    pub content: String,
    /// File names, as JSON: ["clip.mp4"].
    pub files: String,
    pub at: i64,
}

impl Store {
    /// Keeps a copy of a message, and only the newest `keep` in its channel.
    pub fn message_save(&self, guild: &str, m: &SavedMessage, keep: i64) -> Result<()> {
        self.conn().execute(
            "INSERT OR REPLACE INTO backup_messages (guild_id, channel_id, message_id, author_id, author_name, avatar, content, files, at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![guild, m.channel, m.id, m.author, m.name, m.avatar, m.content.chars().take(4000).collect::<String>(), m.files, m.at],
        )?;
        self.conn().execute(
            "DELETE FROM backup_messages WHERE guild_id = ?1 AND channel_id = ?2 AND message_id NOT IN (SELECT message_id FROM backup_messages WHERE guild_id = ?1 AND channel_id = ?2 ORDER BY at DESC LIMIT ?3)",
            params![guild, m.channel, keep.max(1)],
        )?;
        Ok(())
    }
    /// Keeps a copy only when there isn't one yet (filling in from the channel's history).
    pub fn message_save_missing(&self, guild: &str, m: &SavedMessage) -> Result<bool> {
        Ok(self.conn().execute(
            "INSERT OR IGNORE INTO backup_messages (guild_id, channel_id, message_id, author_id, author_name, avatar, content, files, at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![guild, m.channel, m.id, m.author, m.name, m.avatar, m.content.chars().take(4000).collect::<String>(), m.files, m.at],
        )? > 0)
    }
    pub fn message_edit(&self, guild: &str, id: &str, content: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE backup_messages SET content = ? WHERE guild_id = ? AND message_id = ?",
            params![content.chars().take(4000).collect::<String>(), guild, id],
        )?;
        Ok(())
    }
    pub fn message_forget(&self, guild: &str, id: &str) -> Result<()> {
        self.conn().execute("DELETE FROM backup_messages WHERE guild_id = ? AND message_id = ?", [guild, id])?;
        Ok(())
    }
    /// A channel's saved messages, oldest first.
    pub fn saved_messages(&self, guild: &str, channel: &str) -> Result<Vec<SavedMessage>> {
        let mut st = self.conn().prepare_cached("SELECT message_id, channel_id, author_id, author_name, avatar, content, files, at FROM backup_messages WHERE guild_id = ? AND channel_id = ? ORDER BY at ASC")?;
        let rows = st.query_map([guild, channel], |r| {
            Ok(SavedMessage {
                id: r.get(0)?,
                channel: r.get(1)?,
                author: r.get(2)?,
                name: r.get(3)?,
                avatar: r.get(4)?,
                content: r.get(5)?,
                files: r.get(6)?,
                at: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
    /// How many messages are saved, and in how many channels.
    pub fn saved_message_count(&self, guild: &str) -> Result<(i64, i64)> {
        Ok(self.conn().query_row(
            "SELECT COUNT(*), COUNT(DISTINCT channel_id) FROM backup_messages WHERE guild_id = ?",
            [guild],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }
    /// Moves a channel's saved messages to the channel that replaced it (after a restore made it again).
    pub fn saved_messages_move(&self, guild: &str, from: &str, to: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE backup_messages SET channel_id = ? WHERE guild_id = ? AND channel_id = ?",
            [to, guild, from],
        )?;
        Ok(())
    }
}
