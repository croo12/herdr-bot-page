use crate::{
    domain::{
        id,
        task::{StepState, Task},
        Turn, TurnContext,
    },
    infrastructure::{herdr::Herdr, AgentSessions},
    modules::{bots, tasks::save_task, turns::run_or_resume_prompt},
    storage::{EntrySnapshot, Store},
};
use anyhow::{bail, Context, Result};

struct Step {
    bot: String,
    pane: String,
    attempt: String,
    prompt: Option<String>,
}

fn instructions(
    herdr: &Herdr,
    room: &str,
    entry: &EntrySnapshot,
    task: &Task,
    attempt: &str,
) -> Result<String> {
    let bot = task
        .assignee_id
        .as_deref()
        .context("invalid_args: missing assigneeId")?;
    let entry_id = entry.id()?;
    let cli = herdr.cli.to_string_lossy().replace('\\', "/");
    let goal = entry.content();
    let criteria = &task.criteria;
    let checkpoint = task
        .execution
        .as_ref()
        .and_then(|execution| execution.checkpoint.as_deref())
        .unwrap_or_default();
    Ok(format!("You are {bot} in herdr-bot chat {room}. Work on one concrete step toward the goal.
Goal: {goal}
Completion criteria: {criteria}
Previous checkpoint: {checkpoint}
Inspect existing work before acting. Read room context with the CLI if needed: read {room}.
Verify the completion criteria. At the end use the native CLI at {cli} from this pane
(in PowerShell invoke its quoted path with &). Submit exactly one report:
task-report {room} {entry_id} {attempt} <outcome> \"summary\"
Use completed with evidence of verification, continue with progress and the next step, or blocked with the input needed.
Your report is posted as a reply to the original message."))
}

// The assignee handles its own tasks and inbox one turn at a time. The roster lock reserves
// this bot across rooms and permission reviews. Never hold a database transaction during I/O.
fn prepare(
    store: &Store,
    sessions: &AgentSessions,
    room: &str,
    entry_id: &str,
    assignee: &str,
) -> Result<Option<Step>> {
    let _roster = sessions.roster.lock().unwrap();
    let entry = store.tx(|repos, _| repos.transcript.entry(room, entry_id))?;
    let Some(task) = entry.task()? else {
        return Ok(None);
    };
    let Some(execution) = &task.execution else {
        return Ok(None);
    };
    let resume = match execution.state {
        StepState::Running => true,
        StepState::Queued => false,
        _ => return Ok(None),
    };
    let bot = task
        .assignee_id
        .as_deref()
        .context("invalid_args: missing assigneeId")?;
    if bot != assignee || sessions.active.lock().unwrap().contains_key(bot) {
        return Ok(None);
    }
    let (member, pending) = store.tx(|repos, _| {
        Ok((
            repos.chats.snapshot(room)?.has_bot(bot),
            repos.reviews.pending_for(bot)?,
        ))
    })?;
    if pending {
        return Ok(None);
    }
    let pane_result = (|| -> Result<Option<String>> {
        if !member {
            bail!("The assigned bot is no longer in this room.");
        }
        let bot_id = crate::domain::bot::BotId::from(bot);
        let live = if resume {
            let pane = execution
                .pane_id
                .as_deref()
                .context("invalid_args: missing paneId")?;
            let registered = store.tx(|repos, _| repos.bots.registration(&bot_id))?;
            if registered.session.pane_id.as_deref() != Some(pane) {
                bail!("The assigned pane changed.");
            }
            let live = sessions.herdr.get_agent(pane)?;
            if live.name() != Some(bot) || live.pane_id() != Some(pane) {
                bail!("The assigned pane changed.");
            }
            live
        } else {
            bots::connect_for_turn(store, &sessions.herdr, &bot_id)?
        };
        let pane = live.required_pane()?;
        match live.status().unwrap_or_default() {
            "idle" | "done" => {}
            "working" | "blocked" if resume => {}
            "working" | "blocked" => return Ok(None),
            status => bail!("The assigned pane is unavailable ({status})."),
        }
        Ok(Some(pane.into()))
    })();
    let step = store.tx(|repos, events| {
        let mut current = repos.transcript.entry(room, entry_id)?;
        let Some(mut current_task) = current.task()? else {
            return Ok(None);
        };
        let Some(current_execution) = &mut current_task.execution else {
            return Ok(None);
        };
        if current_execution.version != execution.version {
            return Ok(None);
        }
        let pane = match pane_result {
            Ok(Some(pane)) => pane,
            Ok(None) => return Ok(None),
            Err(error) => {
                current_execution.state = StepState::Blocked;
                current_execution.detail = Some(error.to_string());
                save_task(repos, events, room, &mut current, current_task)?;
                return Ok(None);
            }
        };
        let (attempt, prompt) = if resume {
            (
                execution
                    .attempt_id
                    .as_deref()
                    .context("invalid_args: missing attemptId")?
                    .to_owned(),
                None,
            )
        } else {
            let attempt = id();
            let prompt = instructions(&sessions.herdr, room, &current, &task, &attempt)?;
            current_execution.state = StepState::Running;
            current_execution.pane_id = Some(pane.clone());
            current_execution.attempt_id = Some(attempt.clone());
            save_task(repos, events, room, &mut current, current_task)?;
            (attempt, Some(prompt))
        };
        repos.prompts.clear_peer_turn(bot)?;
        Ok(Some(Step {
            bot: bot.into(),
            pane,
            attempt,
            prompt,
        }))
    })?;
    if step.is_some() {
        let review_context = format!(
            "{}\nCompletion criteria: {}",
            entry.content(),
            task.criteria
        );
        sessions.active.lock().unwrap().insert(
            bot.into(),
            Turn::new(
                room,
                &review_context,
                0,
                TurnContext {
                    message_id: Some(entry_id.into()),
                    ..Default::default()
                },
            ),
        );
    }
    Ok(step)
}

pub(crate) fn execute_task(
    store: &Store,
    sessions: &AgentSessions,
    room: &str,
    entry_id: &str,
    assignee: &str,
) -> Result<()> {
    let Some(step) = prepare(store, sessions, room, entry_id, assignee)? else {
        return Ok(());
    };
    let result = run_or_resume_prompt(sessions, &step.bot, &step.pane, step.prompt.as_deref());
    sessions.active.lock().unwrap().remove(&step.bot);
    store.tx(|repos, events| {
        let mut entry = repos.transcript.entry(room, entry_id)?;
        let Some(mut task) = entry.task()? else {
            return Ok(());
        };
        let Some(execution) = &mut task.execution else {
            return Ok(());
        };
        if execution.state == StepState::Running
            && execution.attempt_id.as_deref() == Some(&step.attempt)
        {
            execution.state = StepState::Blocked;
            execution.detail = Some(
                result
                    .err()
                    .map(|error| format!("{error:#}"))
                    .unwrap_or_else(|| {
                        "The bot ended its step without reporting the outcome.".into()
                    }),
            );
            save_task(repos, events, room, &mut entry, task)?;
        }
        Ok(())
    })
}
