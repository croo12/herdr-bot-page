use crate::{
    domain::{
        bot::BotId,
        id,
        prompt::{PendingPrompt, PermissionReview, PromptKind, ReviewDecision},
    },
    infrastructure::{
        herdr::{Herdr, HerdrAgent, ReviewEvidence, ReviewMessage, ReviewRequest},
        AgentSessions,
    },
    storage::{AssignedReview, Events, Repositories, Store, UnassignedReview},
};
use anyhow::{anyhow, bail, Result};

// Only map known, single-use confirmation labels. Providers may put a
// persistent grant directly beside them, or change the order of choices.
fn once_key(prompt: &PendingPrompt) -> Option<&str> {
    let mut matches = prompt.options.iter().filter(|option| {
        matches!(
            option.label.as_str(),
            "Yes"
                | "Yes, proceed (y)"
                | "Yes, just this once (y)"
                | "Yes, grant these permissions for this turn (y)"
        )
    });
    let key = matches.next()?.key.as_str();
    matches.next().is_none().then_some(key)
}
pub(crate) fn revoke_removed_members(
    repos: &Repositories,
    events: &mut Events,
    room_id: &str,
    members: &[String],
) -> Result<()> {
    let rows = repos.reviews.pending_in_room(room_id)?;
    for (target, reviewer, mut entry) in rows {
        if members.contains(&target) && members.contains(&reviewer) {
            continue;
        }
        repos.reviews.revoke(room_id, entry.seq())?;
        if entry.clear_pending_review() {
            repos.update(room_id, &entry, events)?;
        }
    }
    Ok(())
}

// Called with the roster lock after the blocked-prompt snapshot is committed.
pub(crate) fn dispatch_reviews(
    store: &Store,
    sessions: &AgentSessions,
    agents: &[HerdrAgent],
) -> Result<()> {
    let pending = store.tx(|repos, _| repos.reviews.unassigned())?;
    for UnassignedReview {
        chat_id,
        mut entry,
        requester,
        room,
    } in pending
    {
        let (Some(prompt), Some(current)) =
            (entry.reviewable_prompt(), &requester.session.pending_prompt)
        else {
            continue;
        };
        if (entry.requested_reviewer().is_none() && once_key(&prompt).is_none())
            || prompt.signature != current.signature
        {
            continue;
        }
        let target = requester.bot.id.as_str();
        if !room.has_bot(target) {
            continue;
        }
        let (task, available) = {
            let active = sessions.active.lock().unwrap();
            let origin = entry.origin_chat_id().unwrap_or(&chat_id);
            let task = match active.get(target) {
                Some(turn) if turn.context.request_chat(&turn.chat) == origin => turn.task.clone(),
                None if entry.requested_reviewer().is_some() => {
                    let Some(question) = entry.request_message() else {
                        continue;
                    };
                    store.tx(|repos, _| {
                        Ok(repos
                            .transcript
                            .entry(origin, question)?
                            .content()
                            .to_owned())
                    })?
                }
                _ => continue,
            };
            let available = room
                .bot_ids()
                .filter(|member| *member != target && !active.contains_key(*member))
                .filter(|member| {
                    entry
                        .requested_reviewer()
                        .is_none_or(|sender| sender == *member)
                })
                .collect::<Vec<_>>();
            (task, available)
        };
        let peer = store.tx(|repos, _| {
            for candidate in available {
                let peer = repos.bots.registration(&BotId::from(candidate))?;
                let Some(pane) = peer.session.pane_id.as_deref() else {
                    continue;
                };
                if agents.iter().any(|agent| {
                    agent.name() == Some(peer.bot.id.as_str())
                        && agent.pane_id() == Some(pane)
                        && matches!(agent.status(), Some("idle" | "done"))
                }) && !repos.reviews.pending_for(candidate)?
                {
                    return Ok(Some(peer));
                }
            }
            Ok(None)
        })?;
        let Some(peer) = peer else {
            continue;
        };
        let reviewer = peer.bot.id.as_str();
        let pane = peer.session.required_pane()?;
        let ticket = id();
        store.tx(|repos, events| {
            repos
                .reviews
                .assign(&ticket, &chat_id, &entry, target, reviewer, pane)?;
            entry.request_review(reviewer, &peer.bot.name);
            repos.update(&chat_id, &entry, events)?;
            Ok(())
        })?;
        let recent = store.tx(|repos, _| repos.transcript.page_entries(&chat_id, i64::MAX, 24))?;
        let conversation: Vec<_> = recent
            .iter()
            .filter(|entry| matches!(entry.kind(), "message" | "send-message"))
            .map(|entry| ReviewMessage {
                author: entry.author_name(),
                text: entry.content(),
            })
            .collect();
        let request = ReviewRequest {
            reviewer: &peer.bot.name,
            room_name: room.name(),
            ticket: &ticket,
            chat_id: &chat_id,
            messages: &conversation,
            evidence: ReviewEvidence {
                requesting_bot: target,
                task: &task,
                working_directory: requester.bot.working_directory.as_deref(),
                question: &prompt.question,
                body: &prompt.body,
                choices: &prompt.options,
            },
            allow_answer: prompt.kind == PromptKind::Question && !prompt.multi_select,
            allow_once: prompt.kind == PromptKind::Permission
                && !prompt.multi_select
                && once_key(&prompt).is_some(),
        };
        if sessions.herdr.request_review(pane, request).is_err() {
            store.tx(|repos, events| {
                if entry.requested_reviewer().is_some() {
                    repos.reviews.revoke(&chat_id, entry.seq())?;
                    entry.clear_pending_review();
                } else {
                    entry.mark_reviewer_unavailable();
                }
                repos.update(&chat_id, &entry, events)
            })?;
        }
    }
    Ok(())
}

pub(crate) fn has_ticket(store: &Store, ticket: &str) -> Result<bool> {
    store.tx(|repos, _| repos.reviews.ticket_exists(ticket))
}

pub(crate) struct ReviewedPermission {
    pub bot_id: String,
    pub signature: String,
    pub action: ReviewedAction,
    pub audit: PermissionReview,
}
pub(crate) enum ReviewedAction {
    Option(String),
    Text(String),
    Cancel,
}

pub(crate) struct ReviewReply<'a> {
    pub pane: &'a str,
    pub ticket: &'a str,
    pub room: &'a str,
    pub reason: &'a str,
    pub decision: ReviewDecision,
}

/// A human referral is recorded here. A terminal decision is returned for the caller to apply.
pub(crate) fn resolve_reply(
    store: &Store,
    herdr: &Herdr,
    reply: &ReviewReply<'_>,
) -> Result<Option<ReviewedPermission>> {
    let ReviewReply {
        pane,
        ticket,
        room,
        reason,
        decision,
    } = *reply;
    let AssignedReview {
        chat_id,
        mut entry,
        requester,
        reviewer: peer,
    } = store
        .tx(|repos, _| repos.reviews.assignment(ticket, pane, room))?
        .ok_or_else(|| anyhow!("prompt_changed: no pending review assigned to this pane"))?;
    let live = herdr.get_agent(pane)?;
    if live.name() != Some(peer.bot.id.as_str()) || live.pane_id() != Some(pane) {
        bail!("invalid_args: reviewer pane changed");
    }
    let audit = PermissionReview {
        reviewer_id: peer.bot.id.as_str().to_owned(),
        name: peer.bot.name,
        decision,
        reason: reason.trim().to_owned(),
    };
    let prompt = entry
        .reviewable_prompt()
        .ok_or_else(|| anyhow!("prompt_changed: no one-time approval option"))?;
    let action = match decision {
        ReviewDecision::Approve => {
            anyhow::ensure!(
                prompt.kind == PromptKind::Permission && !prompt.multi_select,
                "invalid_answer: expected a single permission"
            );
            ReviewedAction::Option(
                once_key(&prompt)
                    .ok_or_else(|| anyhow!("invalid_answer: no one-time approval option"))?
                    .to_owned(),
            )
        }
        ReviewDecision::Deny => ReviewedAction::Cancel,
        ReviewDecision::Answer => {
            anyhow::ensure!(
                prompt.kind == PromptKind::Question && !prompt.multi_select,
                "invalid_answer: expected a single question"
            );
            if prompt.options.iter().any(|option| {
                option.key == reason && Some(reason) != prompt.free_text_key.as_deref()
            }) {
                ReviewedAction::Option(reason.into())
            } else if prompt.free_text_key.is_some() {
                ReviewedAction::Text(reason.into())
            } else {
                bail!("invalid_answer: choose one of the offered option keys")
            }
        }
        ReviewDecision::Human => {
            entry.set_review(&audit);
            store.tx(|repos, events| {
                if entry.requested_reviewer().is_some() {
                    return repos.refer_prompt_to_user(
                        &chat_id,
                        entry,
                        &requester.bot.id,
                        &audit,
                        &prompt,
                        events,
                    );
                }
                repos.update(&chat_id, &entry, events)?;
                repos.append_review_reply(&chat_id, entry.id()?, &audit, events)?;
                Ok(())
            })?;
            return Ok(None);
        }
    };
    Ok(Some(ReviewedPermission {
        bot_id: requester.bot.id.as_str().to_owned(),
        action,
        signature: prompt.signature,
        audit,
    }))
}
