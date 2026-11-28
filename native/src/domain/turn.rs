use super::DelegationRef;

#[derive(Clone)]
pub(crate) struct Delivery {
    pub chat: String,
    pub bot: String,
    pub seq: i64,
}

#[derive(Clone, Default)]
pub(crate) struct TurnContext {
    pub message_id: Option<String>,
    pub delegation: Option<DelegationRef>,
    pub requester: Option<String>,
    pub return_to: Option<Box<ReplyDestination>>,
}

#[derive(Clone)]
pub(crate) struct ReplyDestination {
    pub chat_id: String,
    pub message_id: Option<String>,
}

impl TurnContext {
    pub fn request_chat<'a>(&'a self, current: &'a str) -> &'a str {
        self.return_to
            .as_ref()
            .map_or(current, |source| source.chat_id.as_str())
    }

    pub fn request_message(&self) -> Option<&str> {
        match &self.return_to {
            Some(source) => source.message_id.as_deref(),
            None => self.message_id.as_deref(),
        }
    }

    pub(crate) fn from_entry(chat: &str, entry: &serde_json::Value) -> Self {
        let message_id = entry["id"].as_str().map(str::to_owned);
        let delegation = if entry["delegation"].is_object() {
            message_id.as_ref().map(|id| DelegationRef {
                chat_id: chat.into(),
                entry_id: id.clone(),
            })
        } else {
            entry["delegatedFrom"].as_object().and_then(|origin| {
                Some(DelegationRef {
                    chat_id: origin.get("chatId")?.as_str()?.into(),
                    entry_id: origin.get("entryId")?.as_str()?.into(),
                })
            })
        };
        Self {
            message_id,
            delegation,
            ..Self::default()
        }
    }
}

pub(crate) struct ChatJob {
    pub delivery: Option<Delivery>,
    pub context: TurnContext,
    pub seed: String,
    pub depth: u8,
}

pub(crate) struct Turn {
    pub delivery: Option<Delivery>,
    pub context: TurnContext,
    pub chat: String,
    pub task: String,
    pub(crate) depth: u8,
    pub(crate) spoken: u8,
    pub(crate) passed: bool,
    pub(crate) asked_peer: bool,
    pub(crate) denial_reason: Option<String>,
}

impl Turn {
    pub(crate) fn new(chat: &str, task: &str, depth: u8, context: TurnContext) -> Self {
        Self {
            delivery: None,
            context,
            chat: chat.into(),
            task: task.into(),
            depth,
            spoken: 0,
            passed: false,
            asked_peer: false,
            denial_reason: None,
        }
    }
}
