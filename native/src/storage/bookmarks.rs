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
        let mut statement=self.db.prepare("SELECT entry.chat,json_extract(entry.data,'$.id'),substr(coalesce(json_extract(entry.data,'$.content'),json_extract(entry.data,'$.message.content'),''),1,160)
         FROM bookmarks saved JOIN entries entry USING(chat,seq) JOIN user_channels channel ON channel.id=entry.chat ORDER BY saved.rowid DESC")?;
        let rows = statement
            .query_map([], |row| {
                Ok(Bookmark {
                    chat_id: row.get(0)?,
                    entry_id: row.get(1)?,
                    preview: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub(crate) fn set_bookmark(&self, chat_id: &str, entry_id: &str, saved: bool) -> Result<()> {
        let seq=self.db.query_row("SELECT entry.seq FROM entries entry JOIN user_channels channel ON channel.id=entry.chat WHERE entry.chat=?1 AND json_extract(entry.data,'$.id')=?2 AND json_extract(entry.data,'$.kind') IN ('message','send-message')",params![chat_id,entry_id],|row|row.get::<_,i64>(0)).optional()?.with_context(||format!("unknown_message: {entry_id}"))?;
        if saved {
            self.db.execute(
                "INSERT OR IGNORE INTO bookmarks(chat,seq) VALUES(?1,?2)",
                params![chat_id, seq],
            )?;
        } else {
            self.db.execute(
                "DELETE FROM bookmarks WHERE chat=?1 AND seq=?2",
                params![chat_id, seq],
            )?;
        }
        Ok(())
    }
}
