use super::{EntrySnapshot, Events, Repositories};
use crate::domain::{
    message::Message, participant::Participant, prompt::ReviewDecision, DelegationRef,
};
use anyhow::Result;
use serde_json::json;

#[derive(Default)]
pub(crate) struct MessageMetadata<'a> {
    pub reply_to: Option<&'a str>,
    pub client_nonce: Option<&'a str>,
    pub rich_text: Option<&'a str>,
    pub review_decision: Option<ReviewDecision>,
    pub delegation: Option<MessageDelegation<'a>>,
}

pub(crate) enum MessageDelegation<'a> {
    Tracker {
        destination: &'a str,
        name: &'a str,
        parent: Option<&'a DelegationRef>,
    },
    From(&'a DelegationRef),
    Reply(&'a DelegationRef),
}

impl Repositories<'_> {
    pub fn append_message(
        &self,
        message: &Message,
        author_name: &str,
        metadata: &MessageMetadata<'_>,
        events: &mut Events,
    ) -> Result<EntrySnapshot> {
        let mut record = match &message.author {
            Participant::User => json!({
                "kind": "message", "role": "user", "isStreaming": false,
                "author": { "id": "user", "name": author_name }, "content": message.content
            }),
            Participant::Bot(bot_id) => json!({
                "kind": "send-message", "author": { "id": bot_id.as_str(), "name": author_name },
                "message": { "type": "text", "content": message.content }
            }),
        };
        if let Some(parent) = metadata.reply_to {
            record["replyTo"] = parent.into();
        }
        if let Some(nonce) = metadata.client_nonce {
            record["clientNonce"] = nonce.into();
        }
        if let Some(rich_text) = metadata.rich_text {
            record["richText"] = rich_text.into();
        }
        if let Some(decision) = metadata.review_decision {
            record["permissionDecision"] = json!(decision);
        }
        match metadata.delegation {
            Some(MessageDelegation::Tracker {
                destination,
                name,
                parent,
            }) => {
                record["replyTo"] = json!(metadata.reply_to);
                record["delegation"] =
                    json!({ "targetChatId": destination, "targetName": name, "state": "queued" });
                if let Some(parent) = parent {
                    record["delegation"]["parentId"] = json!(parent.entry_id);
                }
            }
            Some(MessageDelegation::From(link)) => {
                record["delegatedFrom"] = json!({ "chatId": link.chat_id, "entryId": link.entry_id, "rootId": link.root_id });
            }
            Some(MessageDelegation::Reply(link)) => {
                record["delegationId"] = json!(link.entry_id);
                record["replyTo"] = json!(metadata.reply_to.unwrap_or(&link.root_id));
            }
            None => {}
        }
        self.insert_entry(
            message.channel_id.as_str(),
            message.id.as_str(),
            record,
            events,
        )
        .map(EntrySnapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;

    #[test]
    fn copied_messages_keep_the_author_and_have_their_own_channel_and_id() -> Result<()> {
        let home = tempfile::tempdir()?;
        let store = Store::open(home.path(), |_| {})?;
        let original = Message::new(
            "source".into(),
            Participant::Bot("reviewer".into()),
            "Reviewed",
        );
        let copy = original.copy_to("destination".into());
        assert_ne!(original.id, copy.id);
        store.tx(|repos, events| {
            for message in [&original, &copy] {
                let channel = message.channel_id.as_str();
                repos.chats.save(&json!({"id": channel, "kind": "room"}))?;
                repos.append_message(message, "Reviewer", &MessageMetadata::default(), events)?;
                let row = repos.transcript.by_id(channel, message.id.as_str())?;
                assert_eq!(row["author"]["id"], "reviewer");
                assert_eq!(row["message"]["content"], "Reviewed");
            }
            assert!(!repos.transcript.contains("source", copy.id.as_str())?);
            Ok(())
        })
    }
}
