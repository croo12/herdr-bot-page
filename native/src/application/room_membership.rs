use crate::{
    domain::{bot::BotId, strings},
    infrastructure::AgentSessions,
    modules::{reviews, rooms, tasks},
    storage::{Events, Repositories, Store},
};
use anyhow::{bail, Result};
use serde_json::{json, Value};

pub(crate) fn delete_chats(
    store: &Store,
    sessions: &AgentSessions,
    params: &Value,
) -> Result<Value> {
    let _guard = sessions.roster.lock().unwrap();
    let ids = strings(&params["chatIds"]);
    let mut deleted = vec![];
    for id in ids {
        let chat = store.tx(|repos, _| repos.chats.get(&id))?;
        anyhow::ensure!(
            crate::domain::visible_to(&chat, None),
            "invalid_args: not a participant"
        );
        let related_directs = store.tx(|repos, _| {
            Ok(repos
                .chats
                .list()?
                .into_iter()
                .filter(|chat| {
                    chat["kind"] == "direct" && strings(&chat["memberIds"]).contains(&id)
                })
                .collect::<Vec<_>>())
        })?;
        if sessions.active.lock().unwrap().iter().any(|(bot, turn)| {
            bot == &id || turn.chat == id || related_directs.iter().any(|dm| dm["id"] == turn.chat)
        }) {
            bail!("bot_not_ready: {id} has an active turn")
        }
        if chat["kind"] == "bot" {
            let session = store.tx(|repos, _| repos.bots.session(&BotId::from(id.as_str())))?;
            let agents = sessions.herdr.list_agents()?;
            if let Some(pane) = session.pane_id.as_deref().filter(|pane| {
                agents.iter().any(|agent| {
                    agent.name() == Some(id.as_str()) && agent.pane_id() == Some(*pane)
                })
            }) {
                if session.adopted == Some(true) {
                    sessions.herdr.run(&["agent", "rename", pane, "--clear"])?;
                } else {
                    sessions.herdr.run(&["pane", "close", pane])?;
                }
            }
        }
        store.tx(|repos, events| {
            for mut room in repos.chats.list()? {
                let mut members = strings(&room["memberIds"]);
                if members.contains(&id) {
                    if room["kind"] == "direct" {
                        // Keep the history when a participant is deleted. A new bot reusing
                        // the name must never inherit that participant's old conversation.
                        repos.chats.archive_direct(&room, events)?;
                        continue;
                    }
                    members.retain(|member| member != &id);
                    release_removed_members(
                        repos,
                        events,
                        crate::domain::need(&room, "id")?,
                        &members,
                    )?;
                    room["memberIds"] = json!(members);
                    repos.chats.save(&room)?;
                }
            }
            repos.chats.delete(&id)?;
            repos.chats.notify_list_changed(events)?;
            Ok(())
        })?;
        deleted.push(id);
    }
    Ok(json!({"deletedIds":deleted}))
}

pub(crate) fn set_members(
    store: &Store,
    sessions: &AgentSessions,
    params: &Value,
) -> Result<Value> {
    let _guard = sessions.roster.lock().unwrap();
    store.tx(|repos, events| {
        if let Some(existing) = repos.chats.room_for_request(params["requestId"].as_str())? {
            return Ok(json!({"chat":existing}));
        }
        let members: Vec<String> = serde::Deserialize::deserialize(&params["memberIds"])
            .map_err(|_| anyhow::anyhow!("invalid_args: expected member IDs"))?;
        let snapshot =
            rooms::room_with_members(repos, crate::domain::need(params, "roomId")?, &members)?;
        release_removed_members(repos, events, snapshot.id()?, &members)?;
        repos.chats.save_snapshot(&snapshot, events)?;
        Ok(serde_json::to_value(snapshot)?)
    })
}

fn release_removed_members(
    repos: &Repositories,
    events: &mut Events,
    room_id: &str,
    members: &[String],
) -> Result<()> {
    repos.inbox.keep_members(room_id, members)?;
    reviews::revoke_removed_members(repos, events, room_id, members)?;
    tasks::release_removed_members(repos, events, room_id, members)
}
