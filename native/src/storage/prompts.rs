use super::{EntrySnapshot, Events, MessageMetadata, Repositories};
use crate::domain::{
    message::Message,
    participant::Participant,
    prompt::{PendingPrompt, PermissionReview, PromptAnswer},
};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use serde_json::json;

pub(crate) struct Prompts<'db> {
    db: &'db Connection,
}
impl<'db> Prompts<'db> {
    pub(crate) fn new(db: &'db Connection) -> Self {
        Self { db }
    }

    pub(crate) fn pending(&self, bot: &str) -> Result<Option<(String, EntrySnapshot)>> {
        Ok(self
            .db
            .query_row(
                "SELECT chat,data FROM entries WHERE json_extract(data,'$.kind')='prompt'
             AND json_extract(data,'$.author.id')=? AND json_extract(data,'$.status')='pending'
             ORDER BY rowid DESC LIMIT 1",
                [bot],
                |row| Ok((row.get(0)?, EntrySnapshot(row.get(1)?))),
            )
            .optional()?)
    }
    pub(crate) fn pending_for_delegation(&self, tracker: &str) -> Result<Option<(String, String)>> {
        Ok(self.db.query_row(
            "SELECT chat,json_extract(data,'$.id') FROM entries WHERE json_extract(data,'$.kind')='prompt'
             AND json_extract(data,'$.status')='pending' AND json_extract(data,'$.delegationId')=? ORDER BY rowid LIMIT 1",
            [tracker], |row| Ok((row.get(0)?,row.get(1)?))
        ).optional()?)
    }
    pub(crate) fn matching(
        &self,
        bot: &str,
        signature: &str,
    ) -> Result<Option<(String, EntrySnapshot)>> {
        Ok(self.db.query_row(
            "SELECT chat,data FROM entries WHERE json_extract(data,'$.author.id')=?
             AND json_extract(data,'$.status')='pending' AND json_extract(data,'$.prompt.signature')=?
             ORDER BY rowid DESC LIMIT 1",
            [bot, signature], |row| Ok((row.get(0)?, EntrySnapshot(row.get(1)?))),
        ).optional()?)
    }
}

impl EntrySnapshot {
    pub(crate) fn pending_prompt(
        bot: &str,
        name: &str,
        prompt: &PendingPrompt,
        origin: Option<&str>,
        delegation_id: Option<&str>,
    ) -> Self {
        let mut entry = json!({
            "kind": "prompt", "prompt": prompt, "status": "pending",
            "originChatId": origin, "author": {"id": bot, "name": name},
        });
        if let Some(id) = delegation_id {
            entry["delegationId"] = id.into();
        }
        Self(entry)
    }

    pub(crate) fn matches_prompt(&self, prompt: &PendingPrompt) -> bool {
        self.0["prompt"]["signature"].as_str() == Some(&prompt.signature)
            || self.0["prompt"]["kind"] == "unknown"
    }

    pub(crate) fn set_prompt(&mut self, prompt: &PendingPrompt) {
        self.0["prompt"] = json!(prompt);
    }

    pub(crate) fn resolve_prompt(&mut self) {
        self.0["status"] = "resolved".into();
    }

    pub(crate) fn origin_chat_id(&self) -> Option<&str> {
        self.0["originChatId"].as_str()
    }

    pub(crate) fn set_review(&mut self, review: &PermissionReview) {
        self.0["permissionReview"] = json!({
            "reviewerId": review.reviewer_id, "name": review.name,
            "decision": review.decision, "reason": review.reason,
        });
    }

    pub(crate) fn clear_pending_review(&mut self) -> bool {
        if self.0["permissionReview"]["decision"] == "pending" {
            if let Some(record) = self.0.as_object_mut() {
                record.remove("permissionReview");
                return true;
            }
        }
        false
    }

    pub(crate) fn answer_prompt(&mut self, answer: &PromptAnswer<'_>) {
        self.0["answer"] = match answer {
            PromptAnswer::Option(option) => {
                json!({"kind": "option", "key": option.key, "label": option.label})
            }
            PromptAnswer::Cancelled => json!({"kind": "cancelled"}),
            PromptAnswer::Text(text) => json!({"kind": "text", "text": text}),
        };
        self.0["status"] = "answered".into();
    }
}

impl Repositories<'_> {
    pub fn append_review_reply(
        &self,
        channel: &str,
        prompt_id: &str,
        review: &PermissionReview,
        events: &mut Events,
    ) -> Result<()> {
        let author = Participant::Bot(review.reviewer_id.as_str().into());
        let message = Message::new(channel.into(), author, review.reason.as_str());
        let metadata = MessageMetadata {
            reply_to: Some(prompt_id),
            review_decision: Some(review.decision),
            ..Default::default()
        };
        self.append_message(&message, &review.name, &metadata, events)?;
        Ok(())
    }
}
