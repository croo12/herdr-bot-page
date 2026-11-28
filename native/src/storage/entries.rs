use super::{EntrySnapshot, Events, Repositories, Store, StoreChange};
use crate::domain::participant::Participant;
use crate::domain::{id, now};
use anyhow::Result;
use serde_json::{json, Value};

fn record_latest_entry(chat: &mut Value, entry: &Value) {
    chat["updatedAt"] = entry["timestampMs"].clone();
    chat["lastActivityAt"] = entry["timestampMs"].clone();
    chat["lastMessageAt"] = entry["timestampMs"].clone();
    chat["lastMessagePreview"] = crate::domain::content(entry)
        .chars()
        .take(180)
        .collect::<String>()
        .into();
    chat["lastMessageId"] = entry["id"].clone();
    if entry["kind"] != "message" {
        chat["lastIncomingSeq"] = entry["seq"].clone();
        chat["hasUnread"] = true.into();
        chat["unreadCount"] = (chat["unreadCount"].as_i64().unwrap_or(0) + 1).into();
    }
}

impl Repositories<'_> {
    pub(super) fn append_entry(
        &self,
        chat_id: &str,
        entry: Value,
        events: &mut Events,
    ) -> Result<Value> {
        self.insert_entry(chat_id, &id(), entry, events)
    }

    pub(super) fn insert_entry(
        &self,
        chat_id: &str,
        entry_id: &str,
        mut entry: Value,
        events: &mut Events,
    ) -> Result<Value> {
        let mut chat = self.chats.get(chat_id)?;
        let seq = self.transcript.latest_seq(chat_id)? + 1;
        let timestamp = now();
        entry["seq"] = seq.into();
        entry["id"] = entry_id.into();
        entry["timestampMs"] = timestamp.into();
        self.transcript.insert(chat_id, seq, &entry)?;
        record_latest_entry(&mut chat, &entry);
        if super::channel_members::visible_to(&chat, &Participant::User) {
            events.pending.push(StoreChange::EntryAppended {
                chat_id: chat_id.to_owned(),
                entry: EntrySnapshot(entry.clone()),
            });
        }
        self.chats.save_changed(&chat, events)?;
        Ok(entry)
    }
    pub(super) fn update_entry(
        &self,
        chat_id: &str,
        entry: &Value,
        events: &mut Events,
    ) -> Result<()> {
        self.transcript.update(chat_id, entry)?;
        if self.chats.snapshot(chat_id)?.visible_to(&Participant::User) {
            events.pending.push(StoreChange::EntryUpdated {
                chat_id: chat_id.to_owned(),
                entry: EntrySnapshot(entry.clone()),
            });
        }
        Ok(())
    }
}

impl Store {
    pub(crate) fn notice(&self, target: &str, text: &str) {
        let _ = self.tx(|repos, events| {
            repos.append_entry(target, json!({"kind":"notice","content":text}), events)
        });
    }
}
