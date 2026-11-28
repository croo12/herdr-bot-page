use super::{Chats, Events, Repositories};
use crate::domain::{
    self,
    chat::{ProfileUpdate, RoomDraft},
};
use anyhow::Result;
use serde::Serialize;
use serde_json::{json, Value};

/// Preserves the complete IPC projection, including fields from older profiles.
#[derive(Serialize)]
#[serde(transparent)]
pub(crate) struct ChatSnapshot(pub(super) Value);

impl ChatSnapshot {
    pub fn id(&self) -> Result<&str> {
        domain::need(&self.0, "id")
    }
    pub fn name(&self) -> &str {
        domain::string_field(&self.0, "name")
    }
    pub fn description(&self) -> &str {
        domain::string_field(&self.0, "description")
    }
    pub fn is_bot(&self) -> bool {
        self.0["kind"] == "bot"
    }
    pub fn is_room(&self) -> bool {
        self.0["kind"] == "room"
    }
    pub fn is_direct(&self) -> bool {
        self.0["kind"] == "direct"
    }
    pub fn archived(&self) -> bool {
        self.0["archived"] == true
    }
    pub fn visible_to(&self, bot: Option<&str>) -> bool {
        domain::visible_to(&self.0, bot)
    }
    pub fn members(&self) -> Vec<String> {
        domain::strings(&self.0["memberIds"])
    }
    pub fn has_member(&self, id: &str) -> bool {
        self.0["memberIds"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|member| member == id))
    }
    pub fn set_members(&mut self, members: &[String]) {
        self.0["memberIds"] = json!(members);
    }
    pub fn set_hidden(&mut self, hidden: bool) {
        self.0["isHiddenFromSidebar"] = hidden.into();
    }
    pub fn set_notifications(&mut self, enabled: bool) {
        self.0["notifyOnUpdatesEnabled"] = enabled.into();
    }
    pub fn last_read(&self) -> i64 {
        self.0["lastReadSeq"].as_i64().unwrap_or(0)
    }
    pub fn update_read(&mut self, through: i64, unread: bool, count: i64) {
        if !unread {
            self.0["lastReadSeq"] = through.into();
            self.0["lastViewedAt"] = domain::now().into();
        }
        self.0["hasUnread"] = (unread || count > 0).into();
        self.0["unreadCount"] = count.max(i64::from(unread)).into();
    }
    pub fn apply_profile(&mut self, update: ProfileUpdate) {
        if let Some(name) = update.name {
            self.0["name"] = name.into();
        }
        if let Some(label) = update.label {
            self.0["title"] = label.into();
        }
        if let Some(instruction) = update.instruction {
            self.0["description"] = instruction.into();
        }
        if let Some(color) = update.avatar_color {
            self.0["avatarColor"] = json!(color);
        }
        if let Some(shape) = update.avatar_shape {
            self.0["avatarShape"] = json!(shape);
        }
    }
}

impl Chats<'_> {
    pub fn snapshot(&self, id: &str) -> Result<ChatSnapshot> {
        self.get(id).map(ChatSnapshot)
    }
    pub fn visible_snapshots(&self) -> Result<Vec<ChatSnapshot>> {
        Ok(self.visible_list()?.into_iter().map(ChatSnapshot).collect())
    }
    pub fn save_snapshot(&self, chat: &ChatSnapshot, events: &mut Events) -> Result<()> {
        self.save_changed(&chat.0, events)
    }
    pub fn direct_snapshot(&self, bot: &str, peer: Option<&str>) -> Result<Option<ChatSnapshot>> {
        Ok(self.direct(bot, peer)?.map(ChatSnapshot))
    }
    pub fn open_direct_snapshot(
        &self,
        bot: &str,
        peer: Option<&str>,
        events: &mut Events,
    ) -> Result<ChatSnapshot> {
        self.open_direct(bot, peer, events).map(ChatSnapshot)
    }
    pub fn set_activity(&self, id: &str, running: bool, events: &mut Events) -> Result<()> {
        let mut row = self.get(id)?;
        if row["kind"] != "bot" && row["isRunning"] != running {
            row["isRunning"] = running.into();
            row["currentActivity"] = json!(running.then(|| json!({"verb":"working"})));
            self.save_changed(&row, events)?;
        }
        Ok(())
    }
}

impl Repositories<'_> {
    pub fn insert_room(
        &self,
        id: &str,
        draft: &RoomDraft,
        events: &mut Events,
    ) -> Result<ChatSnapshot> {
        let params = serde_json::to_value(draft)?;
        let room = domain::new_chat(id, "room", &params);
        self.chats.save(&room)?;
        if let Some(request_id) = &draft.request_id {
            self.chats.remember_request(request_id, id)?;
        }
        self.chats.notify_list_changed(events)?;
        Ok(ChatSnapshot(room))
    }
}
