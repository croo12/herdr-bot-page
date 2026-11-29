use super::{EntrySnapshot, Events, Repositories};
use crate::domain::{message::Message, participant::Participant, prompt::ReviewDecision};
use anyhow::Result;
use serde_json::json;

#[derive(Default)]
pub(crate) struct MessageMetadata<'a> {
    pub scheduled_for: Option<&'a str>,
    pub reply_to: Option<&'a str>,
    pub client_nonce: Option<&'a str>,
    pub rich_text: Option<&'a str>,
    pub review_decision: Option<ReviewDecision>,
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
        if let Some(bot) = metadata.scheduled_for {
            record["scheduledFor"] = bot.into();
        }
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
    fn messages_keep_their_author_and_channel() -> Result<()> {
        let home = tempfile::tempdir()?;
        let store = Store::open(home.path(), |_| {})?;
        let original = Message::new(
            "source".into(),
            Participant::Bot("reviewer".into()),
            "Reviewed",
        );
        let second = Message::new(
            "destination".into(),
            Participant::Bot("reviewer".into()),
            "Another message",
        );
        assert_ne!(original.id, second.id);
        store.tx(|repos, events| {
            for message in [&original, &second] {
                let channel = message.channel_id.as_str();
                repos.chats.save(&json!({"id": channel, "kind": "room"}))?;
                repos.append_message(message, "Reviewer", &MessageMetadata::default(), events)?;
                let row = repos.transcript.by_id(channel, message.id.as_str())?;
                assert_eq!(row["author"]["id"], "reviewer");
                assert_eq!(row["message"]["content"], message.content);
            }
            assert!(!repos.transcript.contains("source", second.id.as_str())?);
            Ok(())
        })
    }
}
