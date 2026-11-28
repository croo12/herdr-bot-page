use crate::{
    domain::bot::AvatarColor,
    storage::{ChatSnapshot, Events, Repositories, Store},
};
use anyhow::Result;

pub(crate) fn profile_for_pane(store: &Store, pane: &str) -> Result<ChatSnapshot> {
    store.tx(|repos, _| repos.chats.by_pane(pane))
}

pub(crate) struct ChannelDetailsUpdate {
    pub title: Option<String>,
    pub description: Option<String>,
    pub avatar_color: Option<Option<AvatarColor>>,
    pub avatar_shape: Option<Option<String>>,
}

pub(crate) struct RoomProfileUpdate {
    pub name: Option<String>,
    pub details: ChannelDetailsUpdate,
}

pub(crate) fn update_room_profile(
    repos: &Repositories,
    events: &mut Events,
    mut room: ChatSnapshot,
    update: RoomProfileUpdate,
) -> Result<ChatSnapshot> {
    if let Some(name) = update.name {
        room.set_room_name(name)?;
    }
    update.details.apply(&mut room);
    repos.chats.save_snapshot(room, events)
}

pub(crate) fn update_direct_profile(
    repos: &Repositories,
    events: &mut Events,
    mut direct: ChatSnapshot,
    update: ChannelDetailsUpdate,
) -> Result<ChatSnapshot> {
    update.apply(&mut direct);
    repos.chats.save_snapshot(direct, events)
}

impl ChannelDetailsUpdate {
    fn apply(self, chat: &mut ChatSnapshot) {
        if let Some(title) = self.title {
            chat.set_title(title);
        }
        if let Some(description) = self.description {
            chat.set_description(description);
        }
        if let Some(color) = self.avatar_color {
            chat.set_avatar_color(color.as_ref());
        }
        if let Some(shape) = self.avatar_shape {
            chat.set_avatar_shape(shape);
        }
    }
}
