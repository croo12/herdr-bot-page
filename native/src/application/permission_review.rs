use crate::{
    domain::prompt::{AnswerPrompt, PromptAction, ReviewDecision},
    infrastructure::AgentSessions,
    modules::{prompts, reviews, turns},
    storage::Store,
};
use anyhow::{bail, Context, Result};

pub(crate) enum PostedReply {
    Message(turns::ActionResult),
    Review { decision: ReviewDecision },
}

pub(crate) fn post_reply(
    store: &Store,
    sessions: &AgentSessions,
    user: &str,
    wake_bot: &dyn Fn(&str),
    input: &turns::ActionInput<'_>,
    decision: Option<ReviewDecision>,
) -> Result<PostedReply> {
    if let Some(ticket) = input.reply_to {
        if reviews::has_ticket(store, ticket)? || decision.is_some() {
            let reason = input
                .text
                .filter(|text| !text.trim().is_empty())
                .context("invalid_args: missing text")?;
            let reply = reviews::ReviewReply {
                pane: input.pane,
                room: input.chat_id,
                ticket,
                reason,
                decision: decision
                    .context("invalid_args: specify a review decision with --decision")?,
            };
            return apply_review(store, sessions, user, &reply);
        }
    } else if decision.is_some() {
        bail!("invalid_args: reply to a permission request");
    }
    turns::agent_action(store, sessions, wake_bot, turns::AgentAction::Say, input)
        .map(PostedReply::Message)
}

fn apply_review(
    store: &Store,
    sessions: &AgentSessions,
    user: &str,
    reply: &reviews::ReviewReply<'_>,
) -> Result<PostedReply> {
    // Keep the reviewer, room membership and pending prompt stable through the answer.
    let _guard = sessions.roster.lock().unwrap();
    let decision = reply.decision;
    if let Some(permission) = reviews::resolve_reply(store, &sessions.herdr, reply)? {
        let action = match &permission.action {
            reviews::ReviewedAction::Option(key) => PromptAction::Option(key),
            reviews::ReviewedAction::Text(text) => PromptAction::Text(text),
            reviews::ReviewedAction::Cancel => PromptAction::Cancel,
        };
        let answer = AnswerPrompt {
            bot_id: &permission.bot_id,
            signature: &permission.signature,
            action,
        };
        prompts::answer_locked(store, sessions, user, answer, Some(&permission.audit))?;
    }
    Ok(PostedReply::Review { decision })
}

pub(crate) fn refresh_prompts(store: &Store, sessions: &AgentSessions) -> Result<()> {
    let Ok(_guard) = sessions.roster.try_lock() else {
        return Ok(());
    };
    let bots = store.tx(|repos, _| repos.bots.registrations())?;
    if bots.is_empty() {
        return Ok(());
    }
    let agents = sessions.herdr.list_agents()?;
    prompts::refresh_status(store, sessions, &bots, &agents)?;
    reviews::dispatch_reviews(store, sessions, &agents)
}
