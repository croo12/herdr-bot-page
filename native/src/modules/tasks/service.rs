use crate::{
    domain::{
        now,
        task::{Execution, StepState, Task, TaskStatus},
    },
    storage::{ChatSnapshot, EntrySnapshot, Events, Repositories, Store},
};
use anyhow::{ensure, Context, Result};

fn room(repos: &Repositories, id: &str) -> Result<ChatSnapshot> {
    let chat = repos.chats.snapshot(id)?;
    ensure!(chat.is_room(), "invalid_args: tasks belong to a room");
    Ok(chat)
}

pub(crate) fn list(store: &Store, room_id: &str) -> Result<Vec<EntrySnapshot>> {
    store.tx(|repos, _| {
        room(repos, room_id)?;
        repos.tasks.entries(room_id)
    })
}

fn set_assignee(
    repos: &Repositories,
    events: &mut Events,
    room_id: &str,
    entry: &mut EntrySnapshot,
    mut task: Task,
    assignee: Option<&str>,
) -> Result<()> {
    task.assignee_id = assignee.map(str::to_owned);
    if let Some(old) = task.execution.take() {
        let mut paused = Execution::new(StepState::Paused);
        paused.checkpoint = old.checkpoint;
        task.execution = Some(paused);
    }
    super::execution::save_task(repos, events, room_id, entry, task)
}

pub(crate) fn release_removed_members(
    repos: &Repositories,
    events: &mut Events,
    room_id: &str,
    members: &[String],
) -> Result<()> {
    for mut entry in repos.tasks.entries(room_id)? {
        let task = entry.task()?.context("invalid_args: message has no task")?;
        if task.status != TaskStatus::Completed
            && task
                .assignee_id
                .as_ref()
                .is_some_and(|id| !members.contains(id))
        {
            set_assignee(repos, events, room_id, &mut entry, task, None)?;
        }
    }
    Ok(())
}

pub(crate) fn assign(
    store: &Store,
    room_id: &str,
    entry_id: &str,
    assignee: Option<&str>,
    previous: Option<&str>,
    version: Option<&str>,
) -> Result<EntrySnapshot> {
    store.tx(|repos, events| {
        let mut entry = repos.transcript.entry(room_id, entry_id)?;
        let task = entry.task()?.context("invalid_args: message has no task")?;
        if task.assignee_id.as_deref() == assignee {
            return Ok(entry);
        }
        let room = room(repos, room_id)?;
        ensure!(
            assignee.is_none_or(|id| room.has_member(id)),
            "invalid_args: choose a bot in this room"
        );
        ensure!(
            task.assignee_id.as_deref() == previous && task.version() == version,
            "invalid_args: task has changed"
        );
        ensure!(
            task.execution
                .as_ref()
                .is_none_or(|execution| execution.state != StepState::Running)
                && task.status != TaskStatus::Completed,
            "invalid_args: pause the unfinished task before changing its assignee"
        );
        set_assignee(repos, events, room_id, &mut entry, task, assignee)?;
        Ok(entry)
    })
}

pub(crate) fn track(
    store: &Store,
    chat_id: &str,
    entry_id: &str,
    assignee: Option<&str>,
    criteria: &str,
) -> Result<EntrySnapshot> {
    let criteria = criteria.trim();
    store.tx(|repos, events| {
        let room = room(repos, chat_id)?;
        let mut entry = repos.transcript.entry(chat_id, entry_id)?;
        ensure!(
            entry.kind() == "message" && !entry.content().trim().is_empty(),
            "invalid_args: choose a user message with a goal"
        );
        if let Some(task) = entry.task()? {
            ensure!(
                task.assignee_id.as_deref() == assignee && task.criteria == criteria,
                "invalid_args: this message already tracks a task"
            );
            return Ok(entry);
        }
        ensure!(
            assignee.is_none_or(|id| room.has_member(id)),
            "invalid_args: choose a bot in this room"
        );
        entry.set_task(&Task {
            assignee_id: assignee.map(str::to_owned),
            criteria: criteria.to_owned(),
            status: TaskStatus::Open,
            updated_at: now(),
            execution: None,
        });
        repos.update(chat_id, &entry, events)?;
        Ok(entry)
    })
}

pub(crate) fn set_status(
    store: &Store,
    room: &str,
    id: &str,
    status: TaskStatus,
    previous: TaskStatus,
) -> Result<EntrySnapshot> {
    store.tx(|repos, events| {
        let mut entry = repos.transcript.entry(room, id)?;
        let mut task = entry.task()?.context("invalid_args: message has no task")?;
        ensure!(
            task.execution.is_none(),
            "invalid_args: the task runner manages this status"
        );
        if task.status != status {
            ensure!(
                task.status == previous,
                "invalid_args: task status has changed"
            );
            task.status = status;
            super::execution::save_task(repos, events, room, &mut entry, task)?;
        }
        Ok(entry)
    })
}

pub(crate) fn runnable(store: &Store) -> Result<Vec<(String, String, String)>> {
    store.tx(|repos, _| repos.tasks.runnable())
}
