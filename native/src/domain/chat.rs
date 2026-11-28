use crate::domain::{now, patch, string_field};
use serde_json::{json, Value};
pub(crate) fn visible_to(chat: &Value, bot: Option<&str>) -> bool {
    if chat["kind"] != "direct" {
        return true;
    }
    match bot {
        Some(id) => {
            chat["archived"] != true
                && chat["memberIds"]
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|member| member == id))
        }
        None => chat["includesUser"] == true,
    }
}
pub(crate) fn new_chat(id: &str, kind: &str, params: &Value) -> Value {
    let timestamp = now();
    let mut chat = json!({"id":id,"kind":kind,"name":string_field(params,"name"),"description":"","title":"","avatarShape":null,"avatarColor":null,
        "createdAt":timestamp,"updatedAt":timestamp,"isRunning":false,"currentActivity":null,"lastMessagePreview":null,"lastMessageId":null,
        "hasUnread":false,"unreadCount":0,"lastViewedAt":0,"lastActivityAt":timestamp,"lastReadSeq":0,"lastIncomingSeq":0,"lastMessageAt":0,
        "awaitingUserResponse":null,"notifyOnUpdatesEnabled":true,"isHiddenFromSidebar":false,"isGroup":kind=="room","memberIds":[],"bot":null});
    patch(
        &mut chat,
        params,
        &[
            "description",
            "title",
            "avatarShape",
            "avatarColor",
            "memberIds",
        ],
    );
    chat
}

pub(crate) fn record_latest_entry(chat: &mut Value, entry: &Value) {
    chat["updatedAt"] = entry["timestampMs"].clone();
    chat["lastActivityAt"] = entry["timestampMs"].clone();
    chat["lastMessageAt"] = entry["timestampMs"].clone();
    chat["lastMessagePreview"] = super::content(entry)
        .chars()
        .take(180)
        .collect::<String>()
        .into();
    chat["lastMessageId"] = entry["id"].clone();
    if entry["kind"] != "message" {
        chat["lastIncomingSeq"] = entry["seq"].clone();
        chat["hasUnread"] = true.into();
        chat["unreadCount"] = (chat["unreadCount"].as_i64().unwrap_or(0) + 1).into();
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RoomDraft {
    pub name: String,
    pub member_ids: Vec<String>,
    pub request_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub avatar_shape: Option<String>,
    pub avatar_color: Option<String>,
}

pub(crate) struct ProfileUpdate {
    pub name: Option<String>,
    pub label: Option<String>,
    pub instruction: Option<String>,
    pub avatar_color: Option<Option<crate::domain::bot::AvatarColor>>,
    pub avatar_shape: Option<Option<String>>,
}
