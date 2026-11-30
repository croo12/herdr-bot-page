use super::{ChatSnapshot, EntrySnapshot};
use crate::domain::channel::ChannelScope;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

pub(crate) struct Transcript<'db> {
    pub(super) db: &'db Connection,
}
impl<'db> Transcript<'db> {
    pub(crate) fn new(db: &'db Connection) -> Self {
        Self { db }
    }
    pub(crate) fn page_entries(
        &self,
        chat: &str,
        before: i64,
        limit: i64,
    ) -> Result<Vec<EntrySnapshot>> {
        let mut statement = self
            .db
            .prepare("SELECT data FROM entries WHERE chat=? AND seq<? ORDER BY seq DESC LIMIT ?")?;
        let mut entries = statement
            .query_map(params![chat, before, limit], |row| {
                Ok(EntrySnapshot(row.get(0)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        entries.reverse();
        Ok(entries)
    }
    pub(crate) fn sent_prompts(&self, chat: &str, before: i64) -> Result<Vec<(i64, String)>> {
        let mut query = self.db.prepare(
            "SELECT e.seq, e.data->>'$.content' FROM entries e JOIN user_channels c ON c.id=e.chat
             WHERE e.chat=? AND e.seq<? AND e.data->>'$.kind'='message' AND e.data->>'$.scheduledFor' IS NULL AND length(trim(e.data->>'$.content'))>0
             ORDER BY e.seq DESC LIMIT 50",
        )?;
        let rows = query.query_map(params![chat, before], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub(crate) fn latest_seq(&self, chat: &str) -> Result<i64> {
        Ok(self.db.query_row(
            "SELECT coalesce(max(seq),0) FROM entries WHERE chat=?",
            [chat],
            |row| row.get(0),
        )?)
    }
    pub(crate) fn unread_after(&self, chat: &str, through: i64) -> Result<i64> {
        Ok(self.db.query_row(
            "SELECT count(*) FROM entries
             WHERE chat=? AND seq>? AND json_extract(data,'$.kind')!='message'",
            params![chat, through],
            |row| row.get(0),
        )?)
    }
    pub(super) fn insert(&self, chat: &str, seq: i64, entry: &Value) -> Result<()> {
        self.db.execute(
            "INSERT INTO entries VALUES(?,?,?)",
            params![chat, seq, entry],
        )?;
        Ok(())
    }
    pub(super) fn update(&self, chat: &str, entry: &Value) -> Result<()> {
        self.db.execute(
            "UPDATE entries SET data=? WHERE chat=? AND seq=?",
            params![entry, chat, entry["seq"]],
        )?;
        Ok(())
    }
    pub(super) fn by_id(&self, chat: &str, id: &str) -> Result<Value> {
        Ok(self.db.query_row(
            "SELECT data FROM entries WHERE chat=? AND json_extract(data,'$.id')=?",
            [chat, id],
            |row| row.get(0),
        )?)
    }
    pub(crate) fn contains(&self, chat: &str, id: &str) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM entries WHERE chat=? AND json_extract(data,'$.id')=?)",
            [chat, id],
            |row| row.get(0),
        )?)
    }
    pub(crate) fn existing_message(
        &self,
        chat: &str,
        nonce: &str,
    ) -> Result<Option<EntrySnapshot>> {
        Ok(self
            .db
            .query_row(
                "SELECT data FROM entries WHERE chat=? AND json_extract(data,'$.clientNonce')=?",
                [chat, nonce],
                |row| Ok(EntrySnapshot(row.get(0)?)),
            )
            .optional()?)
    }
    pub(crate) fn thread_entries(&self, chat_id: &str, root: &str) -> Result<Vec<EntrySnapshot>> {
        let mut query = self.db.prepare(
            "WITH RECURSIVE thread(id) AS (
                VALUES (?2)
                UNION
                SELECT json_extract(child.data,'$.id') FROM thread JOIN entries child
                  ON child.chat=?1 AND json_extract(child.data,'$.replyTo')=thread.id
             )
             SELECT data FROM entries WHERE chat=?1 AND json_extract(data,'$.id') IN (SELECT id FROM thread) ORDER BY seq",
        )?;
        let rows = query
            .query_map(params![chat_id, root], |row| Ok(EntrySnapshot(row.get(0)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    // Stream newest first so the caller can stop after the requested number of matches.
    pub(crate) fn visit_chat_messages(
        &self,
        scope: ChannelScope,
        chat_id: Option<&str>,
        mut visit: impl FnMut(ChatSnapshot, EntrySnapshot) -> Result<bool>,
    ) -> Result<()> {
        let mut statement = self.db.prepare(
            "SELECT c.data,e.data FROM entries e JOIN workspace_channels c ON c.id=e.chat
             WHERE (?1 IS NULL OR e.chat=?1) AND json_extract(e.data,'$.kind') IN ('message','send-message')
               AND (?2 OR c.data->>'$.kind' IS NOT 'direct' OR c.data->>'$.includesUser'=1)
             ORDER BY json_extract(e.data,'$.timestampMs') DESC",
        )?;
        let mut rows = statement.query(params![chat_id, scope == ChannelScope::Workspace])?;
        while let Some(row) = rows.next()? {
            if !visit(ChatSnapshot(row.get(0)?), EntrySnapshot(row.get(1)?))? {
                break;
            }
        }
        Ok(())
    }
}
