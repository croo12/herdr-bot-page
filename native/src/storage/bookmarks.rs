use super::Transcript;
use anyhow::{Context, Result};
use rusqlite::{params, OptionalExtension};

pub(crate) struct Bookmark {
    pub chat_id: String,
    pub entry_id: String,
    pub preview: String,
}

impl Transcript<'_> {
    pub(crate) fn bookmarks(&self) -> Result<Vec<Bookmark>> {
        let mut statement = self.db.prepare(
            "SELECT entry.chat, json_extract(entry.data, '$.id'),
                    substr(coalesce(json_extract(entry.data, '$.content'),
                                    json_extract(entry.data, '$.message.content'), ''), 1, 160)
             FROM bookmarks AS saved
             JOIN entries AS entry USING (chat, seq)
             JOIN user_channels AS channel ON channel.id = entry.chat
             ORDER BY saved.rowid DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Bookmark {
                chat_id: row.get(0)?,
                entry_id: row.get(1)?,
                preview: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn set_bookmark(&self, chat_id: &str, entry_id: &str, saved: bool) -> Result<()> {
        let seq: i64 = self
            .db
            .query_row(
                "SELECT entry.seq FROM entries AS entry
             JOIN user_channels AS channel ON channel.id = entry.chat
             WHERE entry.chat = ?1 AND json_extract(entry.data, '$.id') = ?2
               AND json_extract(entry.data, '$.kind') IN ('message', 'send-message')",
                params![chat_id, entry_id],
                |row| row.get(0),
            )
            .optional()?
            .with_context(|| format!("unknown_message: {entry_id}"))?;
        if saved {
            self.db.execute(
                "INSERT OR IGNORE INTO bookmarks(chat, seq) VALUES (?1, ?2)",
                params![chat_id, seq],
            )?;
        } else {
            self.db.execute(
                "DELETE FROM bookmarks WHERE chat = ?1 AND seq = ?2",
                params![chat_id, seq],
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;
    use serde_json::json;

    #[test]
    fn bookmarks_survive_reopen_and_follow_channel_visibility_and_deletion() -> Result<()> {
        let home = tempfile::tempdir()?;
        Store::open(home.path(), |_| {})?.tx(|repos, _| {
            for (channel, visible) in [("shared", true), ("private", false)] {
                repos.chats.save(&json!({"id":channel,"kind":"direct","includesUser":visible}))?;
                repos.transcript.insert(channel, 1, &json!({"id":"original","kind":"send-message","message":{"type":"text","content":"review"}}))?;
            }
            assert!(repos.transcript.set_bookmark("private", "original", true).is_err());
            repos.transcript.set_bookmark("shared", "original", true)?;
            repos.transcript.set_bookmark("shared", "original", true)
        })?;
        Store::open(home.path(), |_| {})?.tx(|repos, _| {
            let saved = repos.transcript.bookmarks()?;
            assert_eq!(saved.len(), 1);
            assert_eq!(saved[0].preview, "review");
            repos.transcript.set_bookmark("shared", "original", false)?;
            assert!(repos.transcript.bookmarks()?.is_empty());
            repos.transcript.set_bookmark("shared", "original", true)?;
            repos.chats.delete("shared")?;
            assert!(repos.transcript.bookmarks()?.is_empty());
            Ok(())
        })
    }
}
