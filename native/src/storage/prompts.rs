use super::{EntrySnapshot, Events, MessageMetadata, Repositories};
use crate::domain::{
    message::Message,
    participant::Participant,
    prompt::{PendingPrompt, PermissionReview, PromptAnswer},
    TurnContext,
};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use serde_json::json;

pub(crate) struct PendingPromptLocation {
    pub chat_id: String,
    pub entry_id: String,
    pub question: String,
    pub bot_name: String,
}

pub(crate) struct Prompts<'db> {
    db: &'db Connection,
}
impl<'db> Prompts<'db> {
    pub(crate) fn new(db: &'db Connection) -> Self {
        Self { db }
    }

    pub(crate) fn record_peer_turn(
        &self,
        bot: &str,
        pane: &str,
        context: &TurnContext,
        chat: &str,
    ) -> Result<()> {
        self.clear_peer_turn(bot)?;
        if let (Some(requester), Some(message)) = (&context.requester, context.request_message()) {
            self.db.execute(
                "INSERT INTO peer_turns(bot,pane,requester,chat,message) VALUES(?,?,?,?,?)",
                rusqlite::params![bot, pane, requester, context.request_chat(chat), message],
            )?;
        }
        Ok(())
    }

    pub(crate) fn peer_turn(&self, bot: &str, pane: &str) -> Result<Option<(String, TurnContext)>> {
        Ok(self
            .db
            .query_row(
                "SELECT chat,requester,message FROM peer_turns WHERE bot=? AND pane=?",
                [bot, pane],
                |row| {
                    Ok((
                        row.get(0)?,
                        TurnContext {
                            requester: Some(row.get(1)?),
                            message_id: Some(row.get(2)?),
                            return_to: None,
                        },
                    ))
                },
            )
            .optional()?)
    }

    pub(crate) fn clear_peer_turn(&self, bot: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM peer_turns WHERE bot=?", [bot])?;
        Ok(())
    }

    pub(crate) fn visible_pending(&self) -> Result<Vec<PendingPromptLocation>> {
        let mut statement = self.db.prepare(
            "SELECT entry.chat, json_extract(entry.data, '$.id'),
                    json_extract(entry.data, '$.prompt.question'), json_extract(bot.data, '$.name')
             FROM entries AS entry
             JOIN user_channels AS channel ON channel.id = entry.chat
             JOIN user_bot_profiles AS bot ON bot.id = coalesce(
                 json_extract(entry.data, '$.promptTargetId'), json_extract(entry.data, '$.author.id'))
             WHERE json_extract(entry.data, '$.kind') = 'prompt'
               AND json_extract(entry.data, '$.status') = 'pending'
               AND json_extract(entry.data, '$.prompt.signature') =
                   json_extract(bot.data, '$.bot.pendingPrompt.signature')
             ORDER BY entry.rowid",
        )?;
        let locations = statement
            .query_map([], |row| {
                Ok(PendingPromptLocation {
                    chat_id: row.get(0)?,
                    entry_id: row.get(1)?,
                    question: row.get(2)?,
                    bot_name: row.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(locations)
    }

    pub(crate) fn pending(&self, bot: &str) -> Result<Option<(String, EntrySnapshot)>> {
        Ok(self
            .db
            .query_row(
                "SELECT chat,data FROM entries WHERE json_extract(data,'$.kind')='prompt'
             AND coalesce(json_extract(data,'$.promptTargetId'),json_extract(data,'$.author.id'))=? AND json_extract(data,'$.status')='pending'
             ORDER BY rowid DESC LIMIT 1",
                [bot],
                |row| Ok((row.get(0)?, EntrySnapshot(row.get(1)?))),
            )
            .optional()?)
    }
    pub(crate) fn observed_for_message(
        &self,
        bot: &str,
        chat: &str,
        message: &str,
        signature: &str,
    ) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM entries WHERE json_extract(data,'$.originChatId')=? AND json_extract(data,'$.requestMessageId')=?
            AND json_extract(data,'$.author.id')=? AND json_extract(data,'$.prompt.signature')=?)",
            rusqlite::params![chat, message, bot, signature],
            |row| row.get(0),
        )?)
    }
    pub(crate) fn matching(
        &self,
        bot: &str,
        signature: &str,
    ) -> Result<Option<(String, EntrySnapshot)>> {
        Ok(self.db.query_row(
                "SELECT chat,data FROM entries WHERE coalesce(json_extract(data,'$.promptTargetId'),json_extract(data,'$.author.id'))=?
             AND json_extract(data,'$.status')='pending' AND json_extract(data,'$.prompt.signature')=?
             ORDER BY rowid DESC LIMIT 1",
            [bot, signature], |row| Ok((row.get(0)?, EntrySnapshot(row.get(1)?))),
        ).optional()?)
    }
}

impl EntrySnapshot {
    pub fn address_prompt(&mut self, reviewer: &str, question: &str, same_chat: bool) {
        self.0["requestedReviewer"] = reviewer.into();
        self.0["requestMessageId"] = question.into();
        if same_chat {
            self.0["replyTo"] = question.into();
        }
    }
    pub fn requested_reviewer(&self) -> Option<&str> {
        self.0["requestedReviewer"].as_str()
    }
    pub fn request_message(&self) -> Option<&str> {
        self.0["requestMessageId"].as_str()
    }
    pub(crate) fn pending_prompt(
        bot: &str,
        name: &str,
        prompt: &PendingPrompt,
        origin: Option<&str>,
    ) -> Self {
        Self(json!({
            "kind": "prompt", "prompt": prompt, "status": "pending",
            "originChatId": origin, "author": {"id": bot, "name": name},
        }))
    }

    pub(crate) fn matches_prompt(&self, prompt: &PendingPrompt) -> bool {
        self.0["prompt"]["signature"].as_str() == Some(&prompt.signature)
            || (self.requested_reviewer().is_none() && self.0["prompt"]["kind"] == "unknown")
    }

    pub(crate) fn opens_as(&self, prompt: &PendingPrompt) -> bool {
        self.0["prompt"]["navigation"] == "questionqueue"
            && prompt.navigation == Some(crate::domain::prompt::Navigation::AsyncQuestion)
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
            PromptAnswer::Cancelled | PromptAnswer::Skipped => json!({"kind": "cancelled"}),
            PromptAnswer::Text(text) => json!({"kind": "text", "text": text}),
        };
        self.0["status"] = "answered".into();
    }
}

impl Repositories<'_> {
    pub fn refer_prompt_to_user(
        &self,
        chat: &str,
        mut entry: EntrySnapshot,
        worker: &crate::domain::bot::BotId,
        review: &PermissionReview,
        prompt: &PendingPrompt,
        events: &mut Events,
    ) -> Result<()> {
        let origin = entry.origin_chat_id().unwrap_or(chat).to_owned();
        let request = entry.request_message();
        let address = if let Some(question) = request {
            self.inbox
                .reply_destination(&origin, question, &review.reviewer_id)?
        } else {
            None
        };
        let address = address.unwrap_or_else(|| crate::domain::ReplyDestination {
            chat_id: origin.clone(),
            message_id: request.map(str::to_owned),
        });
        let channel = self.chats.find(&address.chat_id)?.map(super::ChatSnapshot);
        let destination = if channel.is_some_and(|channel| {
            !channel.archived()
                && channel.has_bot(&review.reviewer_id)
                && channel.visible_to(&Participant::User)
        }) {
            address
        } else {
            crate::domain::ReplyDestination {
                chat_id: self
                    .chats
                    .open_user_direct_id(&review.reviewer_id.as_str().into(), events)?,
                message_id: None,
            }
        };
        entry.resolve_prompt();
        self.update(chat, &entry, events)?;
        let mut referral =
            EntrySnapshot::pending_prompt(&review.reviewer_id, &review.name, prompt, Some(&origin));
        referral.0["promptTargetId"] = json!(worker.as_str());
        referral.0["replyTo"] = json!(destination.message_id);
        referral.set_review(review);
        self.append(&destination.chat_id, referral, events)?;
        let session = self.bots.session(worker)?;
        self.update_bot_status(
            worker,
            session.status.as_deref().unwrap_or("blocked"),
            Some(prompt),
            events,
        )
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_peer_turn_retains_its_original_request_only_on_its_pane() -> Result<()> {
        let home = tempfile::tempdir()?;
        let open = || crate::storage::Store::open(home.path(), |_| {});
        open()?.tx(|repos, _| {
            for id in ["worker", "requester"] {
                repos.chats.save(&json!({"kind":"bot", "id":id}))?;
            }
            repos.chats.save(&json!({"kind":"room","id":"origin"}))?;
            let context = TurnContext {
                requester: Some("requester".into()),
                message_id: Some("clarification".into()),
                return_to: Some(Box::new(crate::domain::ReplyDestination {
                    chat_id: "origin".into(),
                    message_id: Some("original-question".into()),
                })),
            };
            repos
                .prompts
                .record_peer_turn("worker", "original-pane", &context, "other-chat")
        })?;
        open()?.tx(|repos, _| {
            let (chat, context) = repos.prompts.peer_turn("worker", "original-pane")?.unwrap();
            assert_eq!(chat, "origin");
            assert_eq!(context.request_message(), Some("original-question"));
            assert_eq!(context.requester.as_deref(), Some("requester"));
            assert!(repos.prompts.peer_turn("worker", "other-pane")?.is_none());
            repos.prompts.record_peer_turn(
                "worker",
                "original-pane",
                &TurnContext::default(),
                &chat,
            )?;
            assert!(repos
                .prompts
                .peer_turn("worker", "original-pane")?
                .is_none());
            Ok(())
        })
    }

    #[test]
    fn pending_locations_only_include_live_requests_addressed_to_the_user() -> Result<()> {
        let home = tempfile::tempdir()?;
        crate::storage::Store::open(home.path(), |_| {})?.tx(|repos, _| {
            for (channel, visible) in [("shared", true), ("bot-dm", false)] {
                repos.chats.save(&json!({"id":channel,"kind":"direct","includesUser":visible}))?;
            }
            for (id, awaiting) in [("one",true),("two",true),("reviewed",false)] {
                let response = awaiting.then(|| json!({"reason":"approval"}));
                repos.chats.save(&json!({"kind":"bot","id":id,"name":id,"bot":{"status":"blocked","pendingPrompt":{"signature":"live"}},"awaitingUserResponse":response}))?;
            }
            for (index, (channel, author, signature, status)) in [
                ("shared","one","live","pending"), ("shared","two","live","pending"),
                ("shared","one","old","pending"), ("shared","one","live","answered"),
                ("bot-dm","one","live","pending"), ("shared","reviewed","live","pending"),
            ].into_iter().enumerate() {
                let entry = json!({"id":format!("entry-{index}"),"kind":"prompt","status":status,
                    "author":{"id":"reviewer"},"promptTargetId":author,"prompt":{"question":"Run tests?","signature":signature}});
                repos.transcript.insert(channel, index as i64 + 1, &entry)?;
            }
            let visible = repos.prompts.visible_pending()?;
            let locations: Vec<_> = visible.iter().map(|item| (item.bot_name.as_str(),item.entry_id.as_str())).collect();
            assert_eq!(locations,[("one","entry-0"),("two","entry-1")]);
            Ok(())
        })
    }
}
