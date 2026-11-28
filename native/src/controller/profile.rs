use super::field;
use crate::{domain::need, modules::chats::ProfileUpdate};
use anyhow::Result;
use serde_json::Value;

pub(super) fn input(params: &Value) -> Result<ProfileUpdate> {
    Ok(ProfileUpdate {
        name: params
            .get("name")
            .map(|_| need(params, "name").map(str::to_owned))
            .transpose()?,
        label: field(params, "title")?,
        instruction: field(params, "description")?,
        avatar_color: field(params, "avatarColor")?,
        avatar_shape: field(params, "avatarShape")?,
    })
}
