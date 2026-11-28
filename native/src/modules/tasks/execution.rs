use crate::{
    domain::{
        bot::BotId,
        message::Message,
        participant::Participant,
        task::{Execution, Outcome, StepState, Task, TaskStatus},
    },
    storage::{EntrySnapshot, Events, MessageMetadata, Repositories, Store},
};
use anyhow::{bail, ensure, Context, Result};

pub(crate) fn save_task(
    repos: &Repositories,
    events: &mut Events,
    room: &str,
    entry: &mut EntrySnapshot,
    mut task: Task,
) -> Result<()> {
    task.touch();
    entry.set_task(&task);
    repos.update(room, entry, events)
}

#[derive(Clone, Copy)]
pub(crate) enum TaskControl<'a> {
    Run { assignee: &'a str },
    Pause,
}

pub(crate) fn control(
    store: &Store,
    room: &str,
    id: &str,
    version: Option<&str>,
    action: TaskControl,
) -> Result<EntrySnapshot> {
    store.tx(|repos, events| {
        let mut entry = repos.transcript.entry(room, id)?;
        let mut task = entry
            .task()?
            .filter(|task| task.status != TaskStatus::Completed)
            .context("invalid_args: choose an unfinished task")?;
        if let TaskControl::Run { assignee } = action {
            ensure!(
                task.assignee_id.as_deref() == Some(assignee),
                "invalid_args: select the current assigned bot"
            );
        }
        ensure!(
            task.version() == version,
            "invalid_args: execution has changed"
        );
        match action {
            TaskControl::Pause => match &mut task.execution {
                Some(execution) if execution.state == StepState::Queued => {
                    execution.state = StepState::Paused
                }
                Some(execution) if execution.state == StepState::Running => {
                    execution.pause_after_step = Some(true)
                }
                _ => bail!("invalid_args: task is not executing"),
            },
            TaskControl::Run { assignee } => {
                ensure!(
                    task.execution.as_ref().is_none_or(|execution| matches!(
                        execution.state,
                        StepState::Paused | StepState::Blocked
                    )),
                    "invalid_args: task is already executing"
                );
                let execution = task
                    .execution
                    .get_or_insert_with(|| Execution::new(StepState::Queued));
                execution.state = StepState::Queued;
                execution.detail = None;
                execution.pause_after_step = Some(false);
                ensure!(
                    repos.chats.snapshot(room)?.has_bot(assignee),
                    "invalid_args: the assigned bot is no longer in the room"
                );
                task.status = TaskStatus::InProgress;
            }
        }
        save_task(repos, events, room, &mut entry, task)?;
        Ok(entry)
    })
}

pub(crate) struct StepReport<'a> {
    pub room: &'a str,
    pub entry_id: &'a str,
    pub attempt: &'a str,
    pub pane: &'a str,
    pub outcome: Outcome,
    pub summary: &'a str,
}

pub(crate) fn report(store: &Store, report: &StepReport<'_>) -> Result<EntrySnapshot> {
    let StepReport {
        room,
        entry_id,
        attempt,
        pane,
        outcome,
        summary,
    } = *report;
    let summary = summary.trim();
    store.tx(|repos, events| {
        let mut entry = repos.transcript.entry(room, entry_id)?;
        let mut task = entry.task()?.context("invalid_args: message has no task")?;
        let assignee = task
            .assignee_id
            .as_deref()
            .context("invalid_args: missing assigneeId")?;
        let registered = repos.bots.registration(&BotId::from(assignee))?;
        let execution = task
            .execution
            .as_mut()
            .context("invalid_args: only the assigned room bot can report this step")?;
        ensure!(
            execution.pane_id.as_deref() == Some(pane)
                && registered.session.pane_id.as_deref() == Some(pane)
                && repos.chats.snapshot(room)?.has_bot(assignee),
            "invalid_args: only the assigned room bot can report this step"
        );
        if execution.last_report_attempt.as_deref() == Some(attempt)
            && execution.outcome == Some(outcome)
            && execution.checkpoint.as_deref() == Some(summary)
        {
            return Ok(entry);
        }
        ensure!(
            execution.state == StepState::Running
                && execution.attempt_id.as_deref() == Some(attempt),
            "invalid_args: no matching active task step"
        );
        execution.state = match outcome {
            Outcome::Completed => {
                task.status = TaskStatus::Completed;
                StepState::Completed
            }
            Outcome::Blocked => StepState::Blocked,
            Outcome::Continue if execution.checkpoint.as_deref() == Some(summary) => {
                execution.detail = Some("The bot repeated its previous checkpoint.".into());
                StepState::Blocked
            }
            Outcome::Continue if execution.pause_after_step == Some(true) => StepState::Paused,
            Outcome::Continue => StepState::Queued,
        };
        execution.checkpoint = Some(summary.into());
        execution.last_report_attempt = Some(attempt.into());
        execution.outcome = Some(outcome);
        execution.pause_after_step = Some(false);
        let message = Message::new(room.into(), Participant::Bot(registered.bot.id), summary);
        let metadata = MessageMetadata {
            reply_to: Some(entry_id),
            ..Default::default()
        };
        repos.append_message(&message, &registered.bot.name, &metadata, events)?;
        save_task(repos, events, room, &mut entry, task)?;
        Ok(entry)
    })
}
