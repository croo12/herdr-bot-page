use super::{ChatSnapshot, Events, StoreChange};
use crate::domain::participant::Participant;
use crate::domain::{channel::Channel, need};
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
    pub(super) fn direct(&self, bot: &str, peer: Option<&str>) -> Result<Option<Value>> {
        Ok(self
            .db
            .query_row(
                "SELECT data FROM chats WHERE json_extract(data,'$.directPair')=?",
                [Self::direct_pair(bot, peer)],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub(crate) fn archive_direct(
        &self,
        chat: super::ChatSnapshot,
        events: &mut Events,
    ) -> Result<()> {
        if chat.archived() {
            return Ok(());
        }
        let mut archived = if chat.visible_to(&Participant::User) {
            self.user_channel(chat.id()?)?.0
        } else {
            chat.0
        };
        archived["directPair"] = Value::Null;
        archived["archived"] = true.into();
        self.db
            .execute("DELETE FROM inbox WHERE chat=?", [need(&archived, "id")?])?;
        self.save_changed(&archived, events)
    }

    pub(super) fn open_direct(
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
        if let Some(mut row) = self.direct(bot, peer)? {
            row["name"] = profile["name"].clone();
            return Ok(row);
        }
        let mut row = ChatSnapshot::from_channel(
            &Channel::direct(),
            &serde_json::json!({"memberIds":members,"avatarColor":profile["avatarColor"]}),
        )
        .0;
        row["directPair"] = Self::direct_pair(bot, peer).into();
        row["includesUser"] = peer.is_none().into();
        self.save(&row)?;
        if peer.is_none() {
            self.notify_list_changed(events)?;
        }
        row["name"] = profile["name"].clone();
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
    pub(crate) fn room_count(&self) -> Result<usize> {
        Ok(self.db.query_row(
            "SELECT count(*) FROM chats WHERE data->>'$.kind'='room'",
            [],
            |row| row.get(0),
        )?)
    }
    pub(crate) fn visible_snapshots(&self) -> Result<Vec<ChatSnapshot>> {
        let mut query = self.db.prepare(
            "SELECT data FROM user_bot_profiles UNION ALL SELECT data FROM user_channels",
        )?;
        let rows = query.query_map([], |row| Ok(ChatSnapshot(row.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // Include scheduled conversations before a worker has claimed their first message.
    pub(crate) fn running_ids(&self) -> Result<Vec<String>> {
        let mut query = self.db.prepare(
            "SELECT id FROM chats WHERE json_type(data,'$.isRunning')='true'
             UNION SELECT chat FROM inbox WHERE state IN ('queued','working')
               OR (state='pending' AND available<=? AND depth<=2)
             ORDER BY 1",
        )?;
        let rows = query.query_map([crate::domain::now()], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn user_channel(&self, id: &str) -> Result<ChatSnapshot> {
        Ok(self
            .db
            .query_row("SELECT data FROM user_channels WHERE id=?", [id], |row| {
                Ok(ChatSnapshot(row.get(0)?))
            })?)
    }
    pub(crate) fn notify_list_changed(&self, events: &mut Events) -> Result<()> {
        events
            .pending
            .push(StoreChange::ChatListChanged(self.visible_snapshots()?));
        Ok(())
    }

    pub(super) fn get(&self, id: &str) -> Result<Value> {
        self.find(id)?.ok_or_else(|| anyhow!("unknown_chat: {id}"))
    }
    pub(super) fn find(&self, id: &str) -> Result<Option<Value>> {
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
    pub(super) fn save(&self, chat: &Value) -> Result<()> {
        if chat["kind"] == "bot" {
            return super::Bots::new(self.db).save_record(chat);
        }
        self.db.execute(
            "INSERT INTO chats VALUES(?,?) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
            params![need(chat, "id")?, chat],
        )?;
        Ok(())
    }
    pub(super) fn save_changed(&self, chat: &Value, events: &mut Events) -> Result<()> {
        self.save(chat)?;
        self.publish_change(ChatSnapshot(chat.clone()), events)?;
        Ok(())
    }

    pub(super) fn publish_change(
        &self,
        mut chat: ChatSnapshot,
        events: &mut Events,
    ) -> Result<ChatSnapshot> {
        if chat.visible_to(&Participant::User) {
            if chat.is_direct() && !chat.archived() {
                chat = self.user_channel(chat.id()?)?;
            } else if chat.is_bot()
                && chat.0["bot"]["status"] == "blocked"
                && chat.0["awaitingUserResponse"].is_null()
            {
                chat.0["bot"]["pendingPrompt"] = Value::Null;
            }
            events.pending.push(StoreChange::ChatChanged(chat.clone()));
        }
        Ok(chat)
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
    pub fn channels_for_bot(&self, bot: &str) -> Result<Vec<ChatSnapshot>> {
        let mut query = self.db.prepare(
            "SELECT data FROM chats WHERE json_extract(data, '$.kind') IN ('room','direct')
             AND EXISTS (SELECT 1 FROM json_each(data, '$.memberIds') WHERE value = ?)",
        )?;
        let rows = query.query_map([bot], |row| Ok(ChatSnapshot(row.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_room_members(&self, mut room: ChatSnapshot, bot_ids: &[String]) -> Result<()> {
        room.set_bot_members(bot_ids);
        self.save(&room.0)
    }

    pub(crate) fn delete(&self, id: &str) -> Result<()> {
        self.db.execute("DELETE FROM bots WHERE id=?", [id])?;
        self.db.execute("DELETE FROM chats WHERE id=?", [id])?;
        Ok(())
    }
}
