use super::EntrySnapshot;
use crate::domain::task::Task;
use anyhow::Result;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};

pub(crate) struct Tasks<'db> {
    db: &'db Connection,
}

impl<'db> Tasks<'db> {
    pub(crate) fn new(db: &'db Connection) -> Self {
        Self { db }
    }

    pub(crate) fn runnable(&self) -> Result<Vec<(String, String, String)>> {
        let mut statement = self.db.prepare(
            "SELECT chat,json_extract(data,'$.id'),json_extract(data,'$.task.assigneeId') FROM entries
             WHERE json_type(data,'$.task')='object'
             AND json_type(data,'$.task.assigneeId')='text' AND json_extract(data,'$.task.execution.state') IN ('queued','running')
             ORDER BY json_extract(data,'$.task.updatedAt'),seq",
        )?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn entries(&self, room: &str) -> Result<Vec<EntrySnapshot>> {
        let mut statement = self.db.prepare(
            "SELECT data FROM entries WHERE chat=? AND json_type(data,'$.task')='object' ORDER BY seq",
        )?;
        let entries = statement.query_map([room], |row| Ok(EntrySnapshot(row.get(0)?)))?;
        Ok(entries.collect::<rusqlite::Result<_>>()?)
    }
}

impl EntrySnapshot {
    pub(crate) fn task(&self) -> Result<Option<Task>> {
        Ok(Option::<Task>::deserialize(&self.0["task"])?)
    }

    pub(crate) fn set_task(&mut self, task: &Task) {
        let mut updated = json!(task);
        let stored = &mut self.0["task"];
        if stored["assigneeId"] == updated["assigneeId"] {
            if let (Some(next), Some(old)) =
                (updated.get_mut("execution"), stored.get_mut("execution"))
            {
                retain_extra_fields(next, old);
            }
        } else if let Some(execution) = updated.get_mut("execution").and_then(Value::as_object_mut)
        {
            // A reassignment starts a fresh paused execution with just the old checkpoint.
            execution.remove("detail");
        }
        retain_extra_fields(&mut updated, stored);
        *stored = updated;
    }
}

fn retain_extra_fields(updated: &mut Value, stored: &mut Value) {
    if let (Some(updated), Some(stored)) = (updated.as_object_mut(), stored.as_object_mut()) {
        for (key, value) in std::mem::take(stored) {
            updated.entry(key).or_insert(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::task::{Execution, StepState};

    #[test]
    fn task_transition_keeps_extra_fields_from_storage() {
        let mut entry = EntrySnapshot(json!({
            "task": {
                "assigneeId": "reviewer", "criteria": "Reviewed", "status": "in_progress",
                "updatedAt": 100, "externalId": "issue-3",
                "execution": { "state": "queued", "version": "first", "attemptMetadata": [1] }
            }
        }));
        let mut task = entry.task().unwrap().unwrap();
        task.execution.as_mut().unwrap().state = StepState::Paused;
        entry.set_task(&task);
        let stored = &entry.0["task"];
        assert_eq!(
            (
                &stored["externalId"],
                &stored["execution"]["attemptMetadata"]
            ),
            (&json!("issue-3"), &json!([1]))
        );
    }

    #[test]
    fn reassignment_discards_metadata_from_the_former_attempt() {
        let mut entry = EntrySnapshot(json!({
            "task": {
                "assigneeId": "writer", "criteria": "Reviewed", "status": "in_progress",
                "updatedAt": 100,
                "execution": { "state": "paused", "version": "first", "attemptId": "old" }
            }
        }));
        let mut task = entry.task().unwrap().unwrap();
        task.assignee_id = Some("reviewer".into());
        task.execution = Some(Execution::new(StepState::Paused));
        task.touch();
        entry.set_task(&task);
        assert_eq!(
            entry.0["task"]["execution"],
            json!({"state":"paused", "version":task.version()})
        );
    }
}
