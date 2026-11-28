use super::Events;
use crate::domain::{need, new_chat};
use anyhow::anyhow;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
pub(crate) struct Chats<'db> {
    db: &'db Connection,
}
impl<'db> Chats<'db> {
    fn direct_pair(bot: &str, peer: Option<&str>) -> String {
        match peer {
            None => format!("dm:user:{bot}"),
            Some(other) if bot < other => format!("dm:bots:{bot}:{other}"),
            Some(other) => format!("dm:bots:{other}:{bot}"),
        }
    }
    pub(crate) fn direct(&self, bot: &str, peer: Option<&str>) -> Result<Option<Value>> {
        Ok(self
            .db
            .query_row(
                "SELECT data FROM chats WHERE json_extract(data,'$.directPair')=?",
                [Self::direct_pair(bot, peer)],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub(crate) fn archive_direct(&self, chat: &Value, events: &mut Events) -> Result<()> {
        let mut archived = chat.clone();
        archived["directPair"] = Value::Null;
        archived["archived"] = true.into();
        self.db
            .execute("DELETE FROM inbox WHERE chat=?", [need(chat, "id")?])?;
        self.save_changed(&archived, events)
    }

    pub(crate) fn open_direct(
        &self,
        bot: &str,
        peer: Option<&str>,
        events: &mut Events,
    ) -> Result<Value> {
        let profile = self.get(bot)?;
        anyhow::ensure!(
            profile["kind"] == "bot" && Some(bot) != peer,
            "invalid_args: expected a distinct bot"
        );
        let mut members = vec![bot];
        if let Some(other) = peer {
            anyhow::ensure!(
                self.get(other)?["kind"] == "bot",
                "invalid_args: expected bot participant"
            );
            members.push(other);
        }
        members.sort_unstable();
        if let Some(row) = self.direct(bot, peer)? {
            return Ok(row);
        }
        let id = format!("dm:{}", crate::domain::id());
        let mut row = new_chat(
            &id,
            "direct",
            &serde_json::json!({"name":profile["name"],"memberIds":members,"avatarColor":profile["avatarColor"]}),
        );
        row["directPair"] = Self::direct_pair(bot, peer).into();
        row["includesUser"] = peer.is_none().into();
        self.save(&row)?;
        if peer.is_none() {
            self.notify_list_changed(events)?;
        }
        Ok(row)
    }
    pub(crate) fn open_user_direct_id(
        &self,
        bot: &crate::domain::bot::BotId,
        events: &mut Events,
    ) -> Result<String> {
        let direct = self.open_direct(bot.as_str(), None, events)?;
        Ok(need(&direct, "id")?.to_owned())
    }
    pub(crate) fn new(db: &'db Connection) -> Self {
        Self { db }
    }
    pub(crate) fn list(&self) -> Result<Vec<Value>> {
        let mut statement = self
            .db
            .prepare("SELECT data FROM bots UNION ALL SELECT data FROM chats")?;
        let rows = statement
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }
    pub(crate) fn visible_list(&self) -> Result<Vec<Value>> {
        Ok(self
            .list()?
            .into_iter()
            .filter(|chat| crate::domain::visible_to(chat, None))
            .collect())
    }
    pub(crate) fn notify_list_changed(&self, events: &mut Events) -> Result<()> {
        events.record("chat.listChanged", Value::Array(self.visible_list()?));
        Ok(())
    }

    pub(crate) fn get(&self, id: &str) -> Result<Value> {
        self.find(id)?.ok_or_else(|| anyhow!("unknown_chat: {id}"))
    }
    pub(crate) fn find(&self, id: &str) -> Result<Option<Value>> {
        Ok(self
            .db
            .query_row(
                "SELECT data FROM bots WHERE id=?1 UNION ALL SELECT data FROM chats WHERE id=?1",
                [id],
                |row| row.get(0),
            )
            .optional()?)
    }
    pub(crate) fn contains_id(&self, id: &str) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM bots WHERE id=?1 UNION ALL SELECT 1 FROM chats WHERE id=?1)",
            [id], |row| row.get(0),
        )?)
    }
    pub(crate) fn save(&self, chat: &Value) -> Result<()> {
        if chat["kind"] == "bot" {
            return super::Bots::new(self.db).save_record(chat);
        }
        self.db.execute(
            "INSERT INTO chats VALUES(?,?) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
            params![need(chat, "id")?, chat],
        )?;
        Ok(())
    }
    pub(crate) fn save_changed(&self, chat: &Value, events: &mut Events) -> Result<()> {
        self.save(chat)?;
        if crate::domain::visible_to(chat, None) {
            events.record("chat.changed", chat.clone());
        }
        Ok(())
    }

    pub(crate) fn by_pane(&self, pane: &str) -> Result<super::ChatSnapshot> {
        let owner = super::Bots::new(self.db).require_pane_owner(pane)?;
        self.snapshot(owner.as_str())
    }
    pub(crate) fn room_for_request(
        &self,
        request_id: Option<&str>,
    ) -> Result<Option<super::ChatSnapshot>> {
        let Some(request_id) = request_id else {
            return Ok(None);
        };
        Ok(self
            .db
            .query_row(
                "SELECT c.data FROM requests r JOIN chats c ON c.id=r.chat WHERE r.key=?",
                [request_id],
                |row| Ok(super::ChatSnapshot(row.get(0)?)),
            )
            .optional()?)
    }
    pub(crate) fn remember_request(&self, request_id: &str, chat_id: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO requests VALUES(?,?)",
            params![request_id, chat_id],
        )?;
        Ok(())
    }
    pub(crate) fn delete(&self, id: &str) -> Result<()> {
        self.db.execute("DELETE FROM bots WHERE id=?", [id])?;
        self.db.execute("DELETE FROM chats WHERE id=?", [id])?;
        Ok(())
    }
}
