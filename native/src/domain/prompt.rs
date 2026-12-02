use serde::{Deserialize, Serialize};

#[derive(Clone, Copy)]
pub(crate) struct AnswerPrompt<'a> {
    pub bot_id: &'a str,
    pub signature: &'a str,
    pub action: PromptAction<'a>,
}

#[derive(Clone, Copy)]
pub(crate) enum PromptAction<'a> {
    Open,
    Option(&'a str),
    Cancel,
    Next,
    Text(&'a str),
}

pub(crate) enum PromptAnswer<'a> {
    Option(&'a PromptOption),
    Cancelled,
    Skipped,
    Text(String),
}

impl PromptAnswer<'_> {
    pub(crate) fn reply_text(&self) -> &str {
        match self {
            Self::Option(option) => &option.label,
            Self::Cancelled => "Esc",
            Self::Skipped => "Skipped",
            Self::Text(text) => text,
        }
    }

    pub(crate) fn declines_permission(&self) -> bool {
        match self {
            Self::Cancelled => true,
            Self::Option(option) => {
                let label = option.label.to_ascii_lowercase();
                matches!(label.as_str(), "no" | "no (esc)") || label.starts_with("no, ")
            }
            Self::Skipped | Self::Text(_) => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ReviewDecision {
    Approve,
    Answer,
    Deny,
    Human,
}

pub(crate) struct PermissionReview {
    pub reviewer_id: String,
    pub name: String,
    pub decision: ReviewDecision,
    pub reason: String,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PendingPrompt {
    pub signature: String,
    #[serde(default)]
    pub kind: PromptKind,
    pub title: Option<String>,
    pub header: Option<String>,
    pub progress: Option<PromptProgress>,
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub body: Vec<String>,
    #[serde(default)]
    pub options: Vec<PromptOption>,
    #[serde(default)]
    pub multi_select: bool,
    pub free_text_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub navigation: Option<Navigation>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PromptKind {
    Permission,
    Question,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Navigation {
    Cursor,
    Text,
    QuestionQueue,
    AsyncQuestion,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PromptProgress {
    done: usize,
    total: usize,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PromptOption {
    pub key: String,
    pub label: String,
    pub detail: Option<String>,
    pub checked: Option<bool>,
    #[serde(default)]
    pub selected: bool,
}
