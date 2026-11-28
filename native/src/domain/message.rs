use super::{channel::ChannelId, id, participant::Participant};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MessageId(String);

impl MessageId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Message {
    pub id: MessageId,
    pub channel_id: ChannelId,
    pub author: Participant,
    pub content: String,
}

impl Message {
    pub fn new(channel_id: ChannelId, author: Participant, content: impl Into<String>) -> Self {
        Self {
            id: MessageId(id()),
            channel_id,
            author,
            content: content.into(),
        }
    }

    pub fn copy_to(&self, channel_id: ChannelId) -> Self {
        Self::new(channel_id, self.author.clone(), self.content.clone())
    }
}
