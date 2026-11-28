use super::field;
use crate::{
    domain::{need, participant::Participant},
    modules::{bots, chats},
    storage::{ChatSnapshot, Store},
};
use anyhow::{ensure, Result};
use serde_json::Value;

fn name(params: &Value) -> Result<Option<String>> {
    params
        .get("name")
        .map(|_| need(params, "name").map(str::to_owned))
        .transpose()
}

fn bot_update(params: &Value) -> Result<bots::BotProfileUpdate> {
    Ok(bots::BotProfileUpdate {
        name: name(params)?,
        label: field(params, "title")?,
        instruction: field(params, "description")?,
        avatar_color: field(params, "avatarColor")?,
        avatar_shape: field(params, "avatarShape")?,
    })
}

fn channel_details(params: &Value) -> Result<chats::ChannelDetailsUpdate> {
    Ok(chats::ChannelDetailsUpdate {
        title: field(params, "title")?,
        description: field(params, "description")?,
        avatar_color: field(params, "avatarColor")?,
        avatar_shape: field(params, "avatarShape")?,
    })
}

pub(super) fn update_chat(store: &Store, id: &str, params: &Value) -> Result<ChatSnapshot> {
    store.tx(|repos, events| {
        let chat = repos.chats.snapshot(id)?;
        ensure!(
            chat.visible_to(&Participant::User),
            "invalid_args: not a participant"
        );
        if chat.is_bot() {
            return bots::update_profile(repos, events, &id.into(), bot_update(params)?);
        }
        if chat.is_room() {
            let update = chats::RoomProfileUpdate {
                name: name(params)?,
                details: channel_details(params)?,
            };
            return chats::update_room_profile(repos, events, chat, update);
        }
        ensure!(chat.is_direct(), "invalid_args: unknown profile kind");
        ensure!(
            params.get("name").is_none(),
            "invalid_args: direct conversations use the other participant's name"
        );
        chats::update_direct_profile(repos, events, chat, channel_details(params)?)
    })
}

pub(super) fn update_for_pane(store: &Store, pane: &str, params: &Value) -> Result<ChatSnapshot> {
    let update = bot_update(params)?;
    store.tx(|repos, events| {
        let bot = repos.bots.require_pane_owner(pane)?;
        bots::update_profile(repos, events, &bot, update)
    })
}
