use crate::{
    domain::{bot::Bot, DelegationRef, DelegationUpdate, MessageSource},
    infrastructure::AgentSessions,
    storage::{ChatSnapshot, EntrySnapshot, Repositories, Store},
};
use anyhow::{anyhow, bail, Result};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AgentAction {
    Say,
    Pass,
    Delegate,
    Direct,
}

pub(crate) struct ActionInput<'a> {
    pub pane: &'a str,
    pub chat_id: &'a str,
    pub text: Option<&'a str>,
    pub reply_to: Option<&'a str>,
}
pub(crate) enum ActionResult {
    Passed,
    Posted { chat_id: String, entry_id: String },
}

fn message_entry(
    repos: &Repositories,
    chat: &ChatSnapshot,
    bot: &Bot,
    input: &ActionInput,
) -> Result<EntrySnapshot> {
    let text = input
        .text
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| anyhow!("invalid_args: missing text"))?;
    anyhow::ensure!(
        !chat.archived() && chat.has_member(bot.id.as_str()),
        "invalid_args: bot is not a current participant"
    );
    if let Some(parent) = input.reply_to {
        anyhow::ensure!(
            repos.transcript.contains(chat.id()?, parent)?,
            "invalid_args: reply target is not in this chat"
        );
    }
    Ok(EntrySnapshot::bot_message(
        bot.id.as_str(),
        &bot.name,
        text,
        input.reply_to,
    ))
}
pub(crate) fn agent_action(
    store: &Store,
    sessions: &AgentSessions,
    wake_bot: &dyn Fn(&str),
    action: AgentAction,
    input: &ActionInput<'_>,
) -> Result<ActionResult> {
    let pane = input.pane;
    let bot = store.tx(|repos, _| repos.bots.get(&repos.bots.require_pane_owner(pane)?))?;
    let bot_id = bot.id.as_str();
    let requested = input.chat_id;
    let mut active = sessions.active.lock().unwrap();
    if action == AgentAction::Direct && !active.contains_key(bot_id) {
        let (result, recipients) = store.tx(|repos, events| {
            let dm = repos
                .chats
                .open_direct_snapshot(requested, Some(bot_id), events)?;
            let entry = message_entry(repos, &dm, &bot, input)?;
            let entry = repos.append(dm.id()?, entry, events)?;
            let recipients = repos.deliver(&dm, &entry, MessageSource::Bot(bot_id), 0)?;
            Ok((
                ActionResult::Posted {
                    chat_id: dm.id()?.to_owned(),
                    entry_id: entry.id()?.to_owned(),
                },
                recipients,
            ))
        })?;
        drop(active);
        for recipient in recipients {
            wake_bot(&recipient);
        }
        return Ok(result);
    }
    let turn = active
        .get_mut(bot_id)
        .ok_or_else(|| anyhow!("bot_not_ready: no open turn for {bot_id}"))?;
    let cross = matches!(action, AgentAction::Delegate | AgentAction::Direct);
    let target_chat = store.tx(|repos, events| {
        let chat = repos.chats.snapshot(requested)?;
        if cross && chat.is_bot() {
            if turn.depth >= 2 || turn.delegated {
                bail!("invalid_args: delegation is not available for this turn")
            }
            return repos
                .chats
                .open_direct_snapshot(requested, Some(bot_id), events);
        }
        if !cross && requested == bot_id && turn.chat != requested {
            let active_chat = repos.chats.snapshot(&turn.chat)?;
            if active_chat.is_direct() && active_chat.visible_to(None) {
                return Ok(active_chat);
            }
        }
        Ok(chat)
    })?;
    let target = target_chat.id()?;
    if target_chat.archived() {
        bail!("invalid_args: archived conversation")
    }
    if !cross && target != turn.chat {
        bail!("invalid_args: wrong chat for this turn")
    }
    if cross
        && (turn.depth >= 2
            || turn.delegated
            || target == turn.chat
            || target == bot_id
            || (target_chat.is_direct() && target_chat.visible_to(None))
            || (!target_chat.is_bot() && !target_chat.has_member(bot_id)))
    {
        bail!("invalid_args: delegation is not available for this target or turn")
    }
    if turn.passed || turn.spoken >= 2 {
        bail!("bot_not_ready: turn has ended")
    }
    if action == AgentAction::Pass {
        if let Some(delivery) = &turn.delivery {
            store.tx(|repos, events| {
                repos.finish_delivery(delivery, turn.context.delegation.as_ref(), events)
            })?;
        }
        turn.passed = true;
        return Ok(ActionResult::Passed);
    }
    let (posted_entry, recipients) = store.tx(|repos, events| {
        let chat = repos.chats.snapshot(target)?;
        let mut entry = message_entry(repos, &chat, &bot, input)?;
        let parent = turn.context.delegation.as_ref();
        let (posted, recipients) = if cross {
            let origin = parent.map_or(turn.chat.as_str(), |link| &link.chat_id);
            let root = parent
                .map(|link| link.root_id.as_str())
                .or(turn.context.message_id.as_deref());
            let destination = repos.chats.snapshot(requested)?;
            let tracking = entry.delegation_tracker(target, destination.name(), root, parent);
            let tracking = repos.append(origin, tracking, events)?;
            let tracker_id = tracking.id()?;
            let link = DelegationRef {
                chat_id: origin.into(),
                entry_id: tracker_id.into(),
                root_id: root.unwrap_or(tracker_id).into(),
            };
            let posted = if origin == target {
                tracking
            } else {
                entry.set_delegated_from(&link);
                repos.append(target, entry, events)?
            };
            let recipients = repos.deliver(
                &chat,
                &posted,
                MessageSource::Delegation(bot_id),
                turn.depth + 1,
            )?;
            if recipients.is_empty() {
                repos.set_delegation_state(
                    &link,
                    DelegationUpdate::Failed("No recipient for this delegation.".into()),
                    events,
                )?;
            }
            (posted, recipients)
        } else {
            if let Some(link) = parent.filter(|link| link.chat_id == target) {
                entry.link_reply(link);
            }
            let posted = repos.append(target, entry, events)?;
            let recipients =
                repos.deliver(&chat, &posted, MessageSource::Bot(bot_id), turn.depth + 1)?;
            if let Some(link) = parent.filter(|link| link.chat_id != target) {
                if repos.transcript.contains(&link.chat_id, &link.entry_id)? {
                    repos.append(&link.chat_id, posted.reply_in_origin(link), events)?;
                }
            }
            (posted, recipients)
        };
        if let Some(delivery) = &turn.delivery {
            repos.finish_delivery(delivery, parent, events)?;
        }
        Ok((posted, recipients))
    })?;
    turn.spoken += 1;
    if cross {
        turn.delegated = true;
    }
    drop(active);
    for recipient in recipients {
        wake_bot(&recipient);
    }
    Ok(ActionResult::Posted {
        chat_id: target.to_owned(),
        entry_id: posted_entry.id()?.to_owned(),
    })
}
