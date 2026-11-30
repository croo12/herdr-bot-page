use super::ChatSnapshot;
use crate::domain::{channel::ChannelMember, participant::Participant};
use anyhow::Result;
use serde_json::Value;

fn includes_user(chat: &Value) -> bool {
    chat["kind"] == "room" || (chat["kind"] == "direct" && chat["includesUser"] == true)
}

fn bot_ids(chat: &Value) -> impl Iterator<Item = &str> {
    chat["memberIds"]
        .as_array()
        .filter(|_| matches!(chat["kind"].as_str(), Some("room" | "direct")))
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

pub(super) fn visible_to(chat: &Value, viewer: &Participant) -> bool {
    if chat["kind"] != "direct" {
        return true;
    }
    match viewer {
        Participant::User => includes_user(chat),
        Participant::Bot(bot) => {
            chat["archived"] != true && bot_ids(chat).any(|id| id == bot.as_str())
        }
    }
}

impl ChatSnapshot {
    pub fn members(&self) -> Result<impl Iterator<Item = ChannelMember> + '_> {
        let channel_id = self.id()?;
        let user = includes_user(&self.0).then_some(Participant::User);
        let bots = self.bot_ids().map(|id| Participant::Bot(id.into()));
        Ok(user
            .into_iter()
            .chain(bots)
            .map(move |participant| ChannelMember {
                channel_id: channel_id.into(),
                participant,
            }))
    }

    pub fn bot_ids(&self) -> impl Iterator<Item = &str> {
        bot_ids(&self.0)
    }

    pub fn has_bot(&self, bot: &str) -> bool {
        self.bot_ids().any(|id| id == bot)
    }

    pub fn visible_to(&self, viewer: &Participant) -> bool {
        visible_to(&self.0, viewer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stored_channels_expose_the_user_and_bots_as_distinct_participants() -> Result<()> {
        let bot = || Participant::Bot("user".into());
        for (record, expected) in [
            (
                json!({"kind":"room","memberIds":[]}),
                vec![Participant::User],
            ),
            (
                json!({"kind":"room","memberIds":["user"]}),
                vec![Participant::User, bot()],
            ),
            (
                json!({"kind":"direct","includesUser":true,"memberIds":["user"]}),
                vec![Participant::User, bot()],
            ),
            (
                json!({"kind":"direct","includesUser":false,"memberIds":["user","peer"]}),
                vec![bot(), Participant::Bot("peer".into())],
            ),
            (json!({"kind":"bot"}), vec![]),
        ] {
            let mut record = record;
            record["id"] = "target".into();
            let snapshot = ChatSnapshot(record);
            let members = snapshot.members()?.collect::<Vec<_>>();
            let expected = expected
                .into_iter()
                .map(|participant| ChannelMember {
                    channel_id: "target".into(),
                    participant,
                })
                .collect::<Vec<_>>();
            assert_eq!(members, expected);
        }
        Ok(())
    }

    #[test]
    fn reverse_lookup_follows_room_changes_and_preserves_archived_directs() -> Result<()> {
        let home = tempfile::tempdir()?;
        let store = crate::storage::Store::open(home.path(), |_| {})?;
        store.tx(|repos, events| {
            let chats = &repos.chats;
            for (id, kind, members) in [
                ("team", "room", vec!["alice", "bob"]),
                ("design", "room", vec!["bob"]),
                ("dm", "direct", vec!["alice"]),
            ] {
                chats.save(&json!({"id": id, "kind": kind, "memberIds": members}))?;
            }
            let alice_channels = || -> Result<Vec<String>> {
                let mut ids = chats
                    .channels_for_bot("alice")?
                    .iter()
                    .map(|chat| chat.id().map(str::to_owned))
                    .collect::<Result<Vec<_>>>()?;
                ids.sort();
                Ok(ids)
            };
            assert_eq!(alice_channels()?, ["dm", "team"]);
            chats.save_room_members(chats.snapshot("team")?, &["bob".into()])?;
            chats.archive_direct(&chats.snapshot("dm")?, events)?;
            assert_eq!(alice_channels()?, ["dm"]);
            assert!(chats.snapshot("dm")?.archived());
            Ok(())
        })
    }

    #[test]
    fn desktop_observes_peer_conversations_as_they_change() -> Result<()> {
        use crate::domain::{channel::ChannelScope, message::Message};
        use crate::storage::{MessageMetadata, Store, StoreChange};
        use std::sync::mpsc;

        let home = tempfile::tempdir()?;
        let (sender, receiver) = mpsc::channel();
        let store = Store::open(home.path(), move |event| sender.send(event.change).unwrap())?;
        store.tx(|repos, events| {
            for (id, name) in [("alice", "Alice"), ("bob", "Bob")] {
                repos
                    .chats
                    .save(&json!({"id":id,"kind":"bot","name":name}))?;
            }
            let direct = repos
                .chats
                .open_direct_snapshot("bob", Some("alice"), events)?;
            let channel = direct.id()?;
            assert!(!direct.visible_to(&Participant::User));
            assert!(!direct.visible_to(&Participant::Bot("third".into())));
            let message = Message::new(
                channel.into(),
                Participant::Bot("alice".into()),
                "Review this",
            );
            let mut entry =
                repos.append_message(&message, "Alice", &MessageMetadata::default(), events)?;
            entry.toggle_reaction("ok");
            repos.update(channel, &entry, events)?;
            assert!(repos
                .chats
                .visible_snapshots(ChannelScope::UserChannels)?
                .iter()
                .all(|row| row.id().unwrap() != channel));
            Ok(())
        })?;
        let changes: Vec<_> = receiver.try_iter().collect();
        assert!(matches!(&changes[..], [
            StoreChange::ChatListChanged(rows),
            StoreChange::EntryAppended { chat_id, .. },
            StoreChange::ChatChanged(summary),
            StoreChange::EntryUpdated { chat_id: updated, .. },
        ] if rows.iter().any(|row| row.name() == "Alice ↔ Bob")
            && summary.name() == "Alice ↔ Bob" && summary.id()? == chat_id && updated == chat_id));
        Ok(())
    }

    #[test]
    fn archived_user_direct_keeps_its_last_title_when_a_bot_id_is_reused() -> Result<()> {
        let home = tempfile::tempdir()?;
        let store = crate::storage::Store::open(home.path(), |_| {})?;
        store.tx(|repos, events| {
            let chats = &repos.chats;
            chats.save(&json!({"id":"tester","kind":"bot","name":"First"}))?;
            let direct = chats.open_direct_snapshot("tester", None, events)?;
            let id = direct.id()?;
            let mut legacy = chats.get(id)?;
            assert!(legacy.get("name").is_none());
            legacy["name"] = "Old stored name".into();
            chats.save(&legacy)?;
            chats.save(&json!({"id":"tester","kind":"bot","name":"Last"}))?;
            chats.save_changed(&legacy, events)?;
            assert!(matches!(events.pending.last(), Some(crate::storage::StoreChange::ChatChanged(chat)) if chat.name() == "Last"));
            chats.archive_direct(&chats.snapshot(id)?, events)?;
            chats.delete("tester")?;
            chats.save(&json!({"id":"tester","kind":"bot","name":"Replacement"}))?;
            let replacement = chats.open_direct_snapshot("tester", None, events)?;
            assert_ne!(replacement.id()?, id);
            assert_eq!(replacement.name(), "Replacement");
            chats.archive_direct(&chats.snapshot(id)?, events)?;
            assert_eq!(chats.snapshot(id)?.name(), "Last");
            Ok(())
        })
    }

    #[test]
    fn archiving_a_direct_preserves_membership_and_limits_access_to_user_history() {
        let bot = Participant::Bot("alice".into());
        for includes_user in [true, false] {
            let chat = ChatSnapshot(json!({
                "kind":"direct","archived":true,"includesUser":includes_user,"memberIds":["alice"]
            }));
            assert!(chat.has_bot("alice"));
            assert!(!chat.visible_to(&bot));
            assert_eq!(chat.visible_to(&Participant::User), includes_user);
        }
    }
}
