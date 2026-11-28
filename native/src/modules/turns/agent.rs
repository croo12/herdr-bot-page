use crate::{
    domain::{bot::Bot, message::Message, participant::Participant, MessageSource},
    infrastructure::AgentSessions,
    storage::{ChatSnapshot, MessageMetadata, Repositories, Store},
};
use anyhow::{anyhow, bail, Result};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AgentAction {
    Say,
    Pass,
    Message,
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
    let cross = matches!(action, AgentAction::Message | AgentAction::Direct);
    let target_chat = store.tx(|repos, events| {
        let chat = repos.chats.snapshot(requested)?;
        if cross && chat.is_bot() {
            if turn.depth >= 2 || turn.asked_peer {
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
    let destination = turn.context.return_to.as_ref();
    let returning =
        action == AgentAction::Say && destination.is_some_and(|address| address.chat_id == target);
    if !cross && !returning && target != turn.chat {
        bail!("invalid_args: wrong chat for this turn")
    }
    if cross
        && (turn.depth >= 2
            || turn.asked_peer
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
        let reply_to = if returning {
            destination.and_then(|address| address.message_id.as_deref())
        } else if !cross
            && (turn.asked_peer
                || turn.context.requester.is_some()
                || destination.is_some()
                || parent.is_some())
        {
            turn.context.message_id.as_deref()
        } else {
            None
        };
        let metadata = MessageMetadata {
            reply_to: input.reply_to.or(reply_to),
            ..Default::default()
        };
        let posted = repos.append_message(&message, &bot.name, &metadata, events)?;
        if cross {
            repos.inbox.remember_origin(
                target,
                posted.id()?,
                bot_id,
                &turn.chat,
                turn.context.message_id.as_deref(),
            )?;
        } else if let Some(address) = destination.filter(|_| !returning) {
            repos.inbox.remember_origin(
                target,
                posted.id()?,
                bot_id,
                &address.chat_id,
                address.message_id.as_deref(),
            )?;
        }
        let source = if cross {
            MessageSource::PeerRequest(bot_id)
        } else {
            MessageSource::Bot(bot_id)
        };
        let depth = if destination.is_some() {
            1
        } else {
            turn.depth + 1
        };
        let recipients = repos.deliver(&chat, &posted, source, depth)?;
        if cross && recipients.is_empty() {
            bail!("invalid_args: no recipient in the target conversation");
        }
        if let Some(delivery) = &turn.delivery {
            repos.finish_delivery(delivery, parent, events)?;
        }
        Ok((posted, recipients))
    })?;
    turn.spoken += 1;
    if cross {
        turn.asked_peer = true;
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
