use crate::storage::{CommittedEvent, StoreChange};
use serde_json::{json, Value};

impl From<CommittedEvent> for Value {
    fn from(event: CommittedEvent) -> Self {
        let (kind, payload) = match event.change {
            StoreChange::ChatChanged(chat) => ("chat.changed", json!(chat)),
            StoreChange::ChatListChanged(chats) => ("chat.listChanged", json!(chats)),
            StoreChange::EntryAppended { chat_id, entry } => (
                "transcript.entryAppended",
                json!({"chatId": chat_id, "entry": entry}),
            ),
            StoreChange::EntryUpdated { chat_id, entry } => (
                "transcript.entryUpdated",
                json!({"chatId": chat_id, "entry": entry}),
            ),
        };
        json!({"seq": event.seq, "type": kind, "payload": payload})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        channel::{Channel, RoomDetails},
        message::Message,
        participant::Participant,
    };
    use crate::storage::{MessageMetadata, Store};
    use std::sync::mpsc;

    #[test]
    fn emits_committed_changes_in_order_with_the_desktop_payloads() -> anyhow::Result<()> {
        let home = tempfile::tempdir()?;
        let (sender, receiver) = mpsc::channel();
        let store = Store::open(home.path(), move |event| {
            sender.send(Value::from(event)).unwrap()
        })?;
        let room = Channel::room("Build".into())?;
        let chat_id = room.id.as_str();
        let message = Message::new(chat_id.into(), Participant::User, "Ready?");
        store.tx(|repos, events| {
            let details = RoomDetails {
                title: String::new(),
                description: String::new(),
                avatar_shape: None,
                avatar_color: None,
            };
            repos.insert_room(&room, &details, &[], None, events)?;
            let mut entry =
                repos.append_message(&message, "User", &MessageMetadata::default(), events)?;
            entry.toggle_reaction("ok");
            repos.update(chat_id, &entry, events)?;
            assert!(receiver.try_recv().is_err());
            Ok(())
        })?;
        let events: Vec<_> = receiver.try_iter().collect();
        let expected = [
            "chat.listChanged",
            "transcript.entryAppended",
            "chat.changed",
            "transcript.entryUpdated",
        ];
        assert_eq!(events.len(), expected.len());
        for (index, kind) in expected.iter().enumerate() {
            assert_eq!(events[index]["seq"], index + 1);
            assert_eq!(events[index]["type"], *kind);
        }
        assert_eq!(events[0]["payload"][0]["id"], chat_id);
        assert_eq!(events[2]["payload"]["lastMessageId"], message.id.as_str());
        for event in [&events[1], &events[3]] {
            assert_eq!(event["payload"]["chatId"], chat_id);
            assert_eq!(event["payload"]["entry"]["id"], message.id.as_str());
        }
        assert!(events[1]["payload"]["entry"]["reactions"].is_null());
        assert_eq!(events[3]["payload"]["entry"]["reactions"][0]["emoji"], "ok");
        Ok(())
    }
}
