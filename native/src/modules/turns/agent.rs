use crate::{
    domain::{
        bot::Bot, message::Message, participant::Participant, DelegationRef, DelegationUpdate,
        MessageSource,
    },
    infrastructure::AgentSessions,
    storage::{ChatSnapshot, MessageDelegation, MessageMetadata, Repositories, Store},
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

fn compose_message(
    repos: &Repositories,
    chat: &ChatSnapshot,
    bot: &Bot,
    input: &ActionInput,
) -> Result<Message> {
    let text = input
        .text
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| anyhow!("invalid_args: missing text"))?;
    anyhow::ensure!(
        !chat.archived() && chat.has_bot(bot.id.as_str()),
        "invalid_args: bot is not a current participant"
    );
    if let Some(parent) = input.reply_to {
        anyhow::ensure!(
            repos.transcript.contains(chat.id()?, parent)?,
            "invalid_args: reply target is not in this chat"
        );
    }
    Ok(Message::new(
        chat.id()?.into(),
        Participant::Bot(bot.id.clone()),
        text,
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
            let message = compose_message(repos, &dm, &bot, input)?;
            let metadata = MessageMetadata {
                reply_to: input.reply_to,
                ..Default::default()
            };
            let entry = repos.append_message(&message, &bot.name, &metadata, events)?;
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
            if active_chat.is_direct() && active_chat.visible_to(&Participant::User) {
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
            || (target_chat.is_direct() && target_chat.visible_to(&Participant::User))
            || (!target_chat.is_bot() && !target_chat.has_bot(bot_id)))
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
        let message = compose_message(repos, &chat, &bot, input)?;
        let parent = turn.context.delegation.as_ref();
        let (posted, recipients) = if cross {
            let origin = parent.map_or(turn.chat.as_str(), |link| &link.chat_id);
            let root = parent
                .map(|link| link.root_id.as_str())
                .or(turn.context.message_id.as_deref());
            let destination_name = if chat.is_direct() {
                let peer = chat
                    .bot_ids()
                    .find(|member| *member != bot_id)
                    .ok_or_else(|| anyhow!("invalid_args: missing direct participant"))?;
                repos.chats.snapshot(peer)?.name().to_owned()
            } else {
                chat.name().to_owned()
            };
            let tracker = message.copy_to(origin.into());
            let metadata = MessageMetadata {
                reply_to: root,
                delegation: Some(MessageDelegation::Tracker {
                    destination: target,
                    name: &destination_name,
                    parent,
                }),
                ..Default::default()
            };
            let tracking = repos.append_message(&tracker, &bot.name, &metadata, events)?;
            let tracker_id = tracking.id()?;
            let link = DelegationRef {
                chat_id: origin.into(),
                entry_id: tracker_id.into(),
                root_id: root.unwrap_or(tracker_id).into(),
            };
            let posted = if origin == target {
                tracking
            } else {
                let metadata = MessageMetadata {
                    reply_to: input.reply_to,
                    delegation: Some(MessageDelegation::From(&link)),
                    ..Default::default()
                };
                repos.append_message(&message, &bot.name, &metadata, events)?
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
            let metadata = MessageMetadata {
                reply_to: input.reply_to,
                delegation: parent
                    .filter(|link| link.chat_id == target)
                    .map(MessageDelegation::Reply),
                ..Default::default()
            };
            let posted = repos.append_message(&message, &bot.name, &metadata, events)?;
            let recipients =
                repos.deliver(&chat, &posted, MessageSource::Bot(bot_id), turn.depth + 1)?;
            if let Some(link) = parent.filter(|link| link.chat_id != target) {
                if repos.transcript.contains(&link.chat_id, &link.entry_id)? {
                    let reply = message.copy_to(link.chat_id.as_str().into());
                    let metadata = MessageMetadata {
                        delegation: Some(MessageDelegation::Reply(link)),
                        ..Default::default()
                    };
                    repos.append_message(&reply, &bot.name, &metadata, events)?;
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
