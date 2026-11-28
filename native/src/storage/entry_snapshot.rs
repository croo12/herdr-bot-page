use super::{ChatSnapshot, Events, Repositories, Transcript};
use crate::domain::{self, MessageSource};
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
        self.inbox.deliver(chat, &entry.0, source, depth)
    }
}
