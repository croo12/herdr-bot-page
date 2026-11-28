use crate::{domain::channel::RoomDetails, modules::rooms::RoomDraft};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreateRoomRequest {
    name: String,
    member_ids: Vec<String>,
    request_id: Option<String>,
    description: Option<String>,
    title: Option<String>,
    avatar_shape: Option<String>,
    avatar_color: Option<String>,
}

impl From<CreateRoomRequest> for RoomDraft {
    fn from(request: CreateRoomRequest) -> Self {
        Self {
            name: request.name,
            member_ids: request.member_ids,
            request_id: request.request_id,
            details: RoomDetails {
                description: request.description.unwrap_or_default(),
                title: request.title.unwrap_or_default(),
                avatar_shape: request.avatar_shape,
                avatar_color: request.avatar_color,
            },
        }
    }
}
