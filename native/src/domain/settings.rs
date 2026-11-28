use super::bot::PermissionMode;
use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppSettings {
    pub default_working_folder: Option<String>,
    pub default_provider: Option<String>,
    pub default_permission_mode: Option<PermissionMode>,
    pub terminal: Option<String>,
}

pub(crate) struct SettingsUpdate {
    pub default_working_folder: Option<Option<String>>,
    pub default_provider: Option<Option<String>>,
    pub default_permission_mode: Option<Option<PermissionMode>>,
    pub terminal: Option<Option<String>>,
}
