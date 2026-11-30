use super::participant::Participant;

/// The desktop owner can observe all channels without joining a bot conversation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChannelScope {
    UserChannels,
    Workspace,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ChannelId(String);

impl From<&str> for ChannelId {
    fn from(channel: &str) -> Self {
        Self(channel.to_owned())
    }
}

impl ChannelId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct RoomDetails {
    pub title: String,
    pub description: String,
    pub avatar_color: Option<String>,
    pub avatar_shape: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ChannelKind {
    Direct,
    Room { name: String },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Channel {
    pub id: ChannelId,
    pub kind: ChannelKind,
}

impl Channel {
    pub fn direct() -> Self {
        Self {
            id: ChannelId(format!("dm:{}", super::id())),
            kind: ChannelKind::Direct,
        }
    }

    pub fn room(name: String) -> anyhow::Result<Self> {
        anyhow::ensure!(!name.trim().is_empty(), "invalid_args: missing name");
        Ok(Self {
            id: ChannelId(format!("room-{}", super::id())),
            kind: ChannelKind::Room { name },
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ChannelMember {
    pub channel_id: ChannelId,
    pub participant: Participant,
}
