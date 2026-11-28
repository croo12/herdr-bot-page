use super::{ChatSnapshot, Events, Repositories, Transcript};
use crate::domain::{self, DelegationRef, MessageSource};
use anyhow::Result;
use serde::Serialize;
use serde_json::{json, Value};

/// One persisted transcript entry. Mutations retain fields belonging to other features.
#[derive(Serialize)]
#[serde(transparent)]
pub(crate) struct EntrySnapshot(pub(super) Value);

impl EntrySnapshot {
    pub fn id(&self) -> Result<&str> {
        domain::need(&self.0, "id")
    }
    pub fn seq(&self) -> i64 {
        self.0["seq"].as_i64().unwrap_or_default()
    }
    pub fn kind(&self) -> &str {
        domain::string_field(&self.0, "kind")
    }
    pub fn content(&self) -> &str {
        domain::content(&self.0)
    }
    pub fn author_name(&self) -> Option<&str> {
        self.0["author"]["name"].as_str()
    }
    pub fn timestamp(&self) -> Option<u64> {
        self.0["timestampMs"].as_u64()
    }
    pub fn status(&self) -> &str {
        domain::string_field(&self.0, "status")
    }
    pub fn delegation_description(&self) -> Option<(&str, &str)> {
        let info = &self.0["delegation"];
        Some((
            info["targetName"].as_str()?,
            domain::string_field(info, "state"),
        ))
    }
    pub fn permission_decision(&self) -> Option<&str> {
        self.0["permissionDecision"].as_str()
    }
    pub fn toggle_reaction(&mut self, emoji: &str) {
        let mut reactions = match self.0["reactions"].take() {
            Value::Array(reactions) => reactions,
            _ => Vec::new(),
        };
        let reaction = json!({"by":"me","emoji":emoji});
        if let Some(index) = reactions.iter().position(|item| item == &reaction) {
            reactions.remove(index);
        } else {
            reactions.push(reaction);
        }
        self.0["reactions"] = Value::Array(reactions);
    }
    pub fn user_message(
        user: &str,
        text: &str,
        nonce: Option<&str>,
        reply_to: Option<&str>,
        rich_text: Option<&str>,
    ) -> Self {
        let mut record = json!({"kind":"message","role":"user","author":{"id":"user","name":user},"content":text,"isStreaming":false});
        if let Some(nonce) = nonce {
            record["clientNonce"] = nonce.into();
        }
        if let Some(parent) = reply_to {
            record["replyTo"] = parent.into();
        }
        if let Some(rich) = rich_text {
            record["richText"] = rich.into();
        }
        Self(record)
    }
    pub fn bot_message(bot_id: &str, name: &str, text: &str, reply_to: Option<&str>) -> Self {
        let mut record = json!({"kind":"send-message","author":{"id":bot_id,"name":name},"message":{"type":"text","content":text}});
        if let Some(parent) = reply_to {
            record["replyTo"] = parent.into();
        }
        Self(record)
    }
    pub fn delegation_tracker(
        &self,
        target: &str,
        name: &str,
        root: Option<&str>,
        parent: Option<&DelegationRef>,
    ) -> Self {
        let mut record = self.0.clone();
        record["replyTo"] = json!(root);
        record["delegation"] = json!({"targetChatId":target,"targetName":name,"state":"queued"});
        if let Some(link) = parent {
            record["delegation"]["parentId"] = json!(link.entry_id);
        }
        Self(record)
    }
    pub fn set_delegated_from(&mut self, link: &DelegationRef) {
        self.0["delegatedFrom"] =
            json!({"chatId":link.chat_id,"entryId":link.entry_id,"rootId":link.root_id});
    }
    pub fn link_reply(&mut self, link: &DelegationRef) {
        self.0["delegationId"] = json!(link.entry_id);
        if self.0["replyTo"].is_null() {
            self.0["replyTo"] = json!(link.root_id);
        }
    }
    pub fn reply_in_origin(&self, link: &DelegationRef) -> Self {
        Self(
            json!({"kind":"send-message","author":self.0["author"],"message":self.0["message"],
            "replyTo":link.root_id,"delegationId":link.entry_id}),
        )
    }
}

impl Transcript<'_> {
    pub fn entry(&self, chat: &str, id: &str) -> Result<EntrySnapshot> {
        self.by_id(chat, id).map(EntrySnapshot)
    }
}

impl Repositories<'_> {
    pub fn append(
        &self,
        chat: &str,
        entry: EntrySnapshot,
        events: &mut Events,
    ) -> Result<EntrySnapshot> {
        self.append_entry(chat, entry.0, events).map(EntrySnapshot)
    }
    pub fn update(&self, chat: &str, entry: &EntrySnapshot, events: &mut Events) -> Result<()> {
        self.update_entry(chat, &entry.0, events)
    }
    pub fn deliver(
        &self,
        chat: &ChatSnapshot,
        entry: &EntrySnapshot,
        source: MessageSource<'_>,
        depth: u8,
    ) -> Result<Vec<String>> {
        self.inbox.deliver(&chat.0, &entry.0, source, depth)
    }
}
