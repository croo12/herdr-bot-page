use crate::domain::{id, now};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TaskStatus {
    Open,
    InProgress,
    Completed,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum StepState {
    Queued,
    Running,
    Paused,
    Blocked,
    Completed,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Outcome {
    Completed,
    Blocked,
    Continue,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Task {
    pub assignee_id: Option<String>,
    pub criteria: String,
    pub status: TaskStatus,
    pub updated_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution: Option<Execution>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Execution {
    pub version: Option<String>,
    pub state: StepState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkpoint: Option<String>,
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pause_after_step: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pane_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_report_attempt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
}

impl Execution {
    pub fn new(state: StepState) -> Self {
        Self {
            state,
            version: None,
            checkpoint: None,
            detail: None,
            pause_after_step: None,
            pane_id: None,
            attempt_id: None,
            last_report_attempt: None,
            outcome: None,
        }
    }
}

impl Task {
    pub fn version(&self) -> Option<&str> {
        self.execution.as_ref()?.version.as_deref()
    }

    /// Rotate the execution version so a delayed click cannot restart a newer step.
    pub fn touch(&mut self) {
        self.updated_at = now();
        if let Some(execution) = &mut self.execution {
            execution.version = Some(id());
        }
    }
}
