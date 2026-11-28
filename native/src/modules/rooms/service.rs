use crate::{
    domain::{
        bot::BotId,
        channel::{Channel, RoomDetails},
    },
    storage::{ChatSnapshot, Repositories, Store},
};
use anyhow::{bail, ensure, Result};
use std::collections::HashSet;

pub(crate) struct RoomDraft {
    pub name: String,
    pub member_ids: Vec<String>,
    pub details: RoomDetails,
    pub request_id: Option<String>,
}

pub(crate) fn set_activity(store: &Store, target: &str, running: bool) {
    let _ = store.tx(|repos, events| repos.chats.set_activity(target, running, events));
}
pub(crate) fn create_room(store: &Store, draft: RoomDraft) -> Result<ChatSnapshot> {
    store.tx(|repos, events| {
        if let Some(existing) = repos.chats.room_for_request(draft.request_id.as_deref())? {
            return Ok(existing);
        }
        validate_members(repos, &draft.member_ids)?;
        let room = Channel::room(draft.name)?;
        repos.insert_room(
            &room,
            &draft.details,
            &draft.member_ids,
            draft.request_id.as_deref(),
            events,
        )
    })
}
pub(crate) fn room_with_members(
    repos: &Repositories,
    room_id: &str,
    members: &[String],
) -> Result<ChatSnapshot> {
    validate_members(repos, members)?;
    let mut room = repos.chats.snapshot(room_id)?;
    ensure!(room.is_room(), "unknown_room: expected a room");
    room.set_bot_members(members);
    Ok(room)
}
fn validate_members(repos: &Repositories, members: &[String]) -> Result<()> {
    ensure!(members.len() <= 6, "too_many_members: maximum six bots");
    let mut seen = HashSet::new();
    for member in members {
        if !repos.bots.contains(&BotId::from(member.as_str()))? || !seen.insert(member) {
            bail!("invalid_args: invalid room member {member}")
        }
    }
    Ok(())
}
