use crate::{
    domain::{bot::BotId, TurnContext},
    infrastructure::{
        herdr::{has_error_code, HerdrAgent},
        AgentSessions,
    },
    storage::Store,
};
use anyhow::{bail, Result};

pub(crate) fn run_chat_turn(
    store: &Store,
    sessions: &AgentSessions,
    bot: &str,
    pane: &str,
    target: &str,
    seed: &str,
    context: &TurnContext,
) -> Result<()> {
    let (profile, entries, room, return_instruction) = store.tx(|repos, _| {
        let mut return_instruction = String::new();
        if let Some(address) = &context.return_to {
            let origin = repos.chats.snapshot(&address.chat_id)?;
            if !origin.archived() && origin.has_bot(bot) {
                let original = address.message_id.as_deref()
                    .map(|id| repos.transcript.entry(&address.chat_id, id)).transpose()?;
                return_instruction = format!("This is a reply to your question. Continue here for clarification, or write your own answer with say {} \"your answer\". Original request: {}",
                    address.chat_id, original.as_ref().map_or("", |entry| entry.content()));
            }
        }
        Ok((
            repos.bots.get(&BotId::from(bot))?,
            repos.transcript.page_entries(target, i64::MAX, 24)?,
            repos.chats.snapshot(target)?,
            return_instruction,
        ))
    })?;
    let history = entries
        .iter()
        .filter(|entry| matches!(entry.kind(), "message" | "send-message" | "prompt"))
        .map(|entry| {
            let author = entry.author_name().unwrap_or_default();
            if entry.kind() == "prompt" {
                format!(
                    "{author} requested permission or input: {} [{}]",
                    entry.content(),
                    entry.status()
                )
            } else if let Some(decision) = entry.permission_decision() {
                format!("{author} ({decision}): {}", entry.content())
            } else {
                format!("{author}: {}", entry.content())
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let cli = sessions.herdr.cli.to_string_lossy().replace('\\', "/");
    let reply_instruction = context.message_id.as_deref().filter(|_| room.is_room()).map_or_else(String::new, |id| {
        format!("In this room, ask a teammate by mentioning @<bot-id>. To answer this message in its thread, use say --reply-to {id} {target} \"your reply\". A reply to another bot is delivered to its inbox.")
    });
    let requester_instruction = context.requester.as_deref().map_or_else(String::new, |requester| {
        format!("Your requester is teammate {requester}. The app sends your terminal approval requests to {requester} for review.")
    });
    let prompt = format!(
        "You are {name} (bot ID {bot_id}) in herdr-bot chat {target}. Role: {instruction}. Members: {members:?}.\n\
        Use the native CLI at {cli} from this pane. Run it with arguments: say {target} \"your reply\" (or pass {target} if finished). \
        Call the CLI to post; terminal output is private. In PowerShell invoke a quoted path with &. \
        Use inbox to check for messages addressed to you across chats. To ask a teammate, use message <bot-or-room-id> \"your question\". The reply comes back to you.\n\
        {reply_instruction}\n{requester_instruction}\n{return_instruction}\nCurrent request:\n{seed}\nRecent conversation:\n{history}",
        name = profile.name,
        bot_id = profile.id.as_str(),
        instruction = profile.instruction,
        members = room.bot_ids().collect::<Vec<_>>(),
    );
    run_or_resume_prompt(sessions, bot, pane, Some(&prompt))?;
    // Esc can finish the provider turn before the answer transaction commits.
    let denial = {
        let _roster = sessions.roster.lock().unwrap();
        sessions
            .active
            .lock()
            .unwrap()
            .get(bot)
            .filter(|turn| turn.spoken == 0 && !turn.passed)
            .and_then(|turn| turn.denial_reason.clone())
    };
    if let Some(reason) = denial {
        follow_up_on_denial(sessions, bot, pane, target, &reason)?;
    }
    Ok(())
}

fn follow_up_on_denial(
    sessions: &AgentSessions,
    bot: &str,
    pane: &str,
    target: &str,
    reason: &str,
) -> Result<()> {
    let herdr = &sessions.herdr;
    let agent = herdr.get_agent(pane)?;
    if agent.name() != Some(bot)
        || agent.pane_id() != Some(pane)
        || !matches!(agent.status().unwrap_or_default(), "idle" | "done")
    {
        bail!("bot_not_ready: the original pane is no longer available for the denial reply");
    }
    let cli = herdr.cli.to_string_lossy().replace('\\', "/");
    let instruction = format!("The permission request was denied. Reason: {reason}\n\
        Continue the conversation in its language. Respect the denial. Do not execute or retry the denied operation. \
        If a revised action is appropriate, request fresh permission for it. Otherwise explain what input you need. \
        Post your next step to the room with the native CLI at {cli} using arguments: say {target} \"your reply\". \
        In PowerShell use & before the quoted executable path.");
    run_or_resume_prompt(sessions, bot, pane, Some(&instruction))
}

fn wait_after_stalled_prompt(
    sessions: &AgentSessions,
    bot: &str,
    pane: &str,
    timeout_ms: u64,
    stalled: anyhow::Error,
) -> Result<HerdrAgent> {
    let herdr = &sessions.herdr;
    // A stale "done" can belong to the previous turn. Wait for the new turn
    // to start without submitting the prompt a second time.
    let grace_ms = timeout_ms.min(30_000);
    match herdr.agent_snapshot(
        &[
            "agent",
            "wait",
            pane,
            "--until",
            "working",
            "--until",
            "blocked",
            "--timeout",
            &grace_ms.to_string(),
        ],
        grace_ms.div_ceil(1000) + 10,
    ) {
        Err(error) if has_error_code(&error, "timeout") => {
            let agent = herdr.get_agent(pane)?;
            if agent.name() == Some(bot)
                && agent.pane_id() == Some(pane)
                && matches!(agent.status().unwrap_or_default(), "done" | "idle")
                && !sessions
                    .active
                    .lock()
                    .unwrap()
                    .get(bot)
                    .is_some_and(|turn| turn.passed || turn.spoken > 0)
            {
                return Err(stalled);
            }
            Ok(agent)
        }
        result => result,
    }
}

pub(crate) fn run_or_resume_prompt(
    sessions: &AgentSessions,
    bot: &str,
    pane: &str,
    prompt: Option<&str>,
) -> Result<()> {
    let herdr = &sessions.herdr;
    let timeout = std::env::var("HERDR_BOT_TURN_TIMEOUT_MS")
        .ok()
        .and_then(|timeout| timeout.parse::<u64>().ok())
        .unwrap_or(180000)
        .clamp(1000, 3600000);
    let limit = timeout.to_string();
    let command_timeout = timeout.div_ceil(1000) + 10;
    let mut result = match prompt {
        Some(text) => match herdr.agent_snapshot(
            &["agent", "prompt", pane, text, "--wait", "--timeout", &limit],
            command_timeout,
        ) {
            Err(error) if has_error_code(&error, "agent_prompt_stalled") => Ok(
                wait_after_stalled_prompt(sessions, bot, pane, timeout, error)?,
            ),
            result => result,
        },
        None => herdr.get_agent(pane),
    };
    loop {
        // Once submitted, a slow turn and an approval both retain their original
        // chat and CLI reply channel. Only the status wait may be repeated.
        let agent = match result {
            Ok(snapshot) => snapshot,
            Err(error) if has_error_code(&error, "timeout") => {
                let snapshot = herdr.get_agent(pane)?;
                if snapshot.status() == Some("unknown") {
                    return Err(error);
                }
                snapshot
            }
            Err(error) => return Err(error),
        };
        if agent.name() != Some(bot) || agent.pane_id() != Some(pane) {
            bail!("bot_not_ready: pane has changed");
        }
        match agent.status().unwrap_or_default() {
            "done" | "idle" => return Ok(()),
            "working" | "blocked" => {}
            status => bail!("bot_not_ready: agent status is {status}"),
        }
        result = herdr.agent_snapshot(
            &[
                "agent",
                "wait",
                pane,
                "--until",
                "done",
                "--until",
                "idle",
                "--timeout",
                &limit,
            ],
            command_timeout,
        );
    }
}
