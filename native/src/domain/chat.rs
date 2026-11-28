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
