mod profile;
mod service;

pub(crate) use profile::{
    profile_for_pane, update_direct_profile, update_room_profile, ChannelDetailsUpdate,
    RoomProfileUpdate,
};
pub(crate) use service::{edit_chat, find_chats, ChatEdit};
