use crate::{
    domain::settings::{AppSettings, SettingsUpdate},
    storage::Store,
};
use anyhow::Result;

pub(crate) fn get_settings(store: &Store) -> Result<AppSettings> {
    store.tx(|repos, _| repos.settings.get())
}

pub(crate) fn update_settings(store: &Store, update: SettingsUpdate) -> Result<AppSettings> {
    store.tx(|repos, _| {
        let mut settings = repos.settings.get()?;
        if let Some(folder) = update.default_working_folder {
            settings.default_working_folder = folder;
        }
        if let Some(provider) = update.default_provider {
            settings.default_provider = provider;
        }
        if let Some(mode) = update.default_permission_mode {
            settings.default_permission_mode = mode;
        }
        if let Some(terminal) = update.terminal {
            settings.terminal = terminal;
        }
        repos.settings.save(&settings)?;
        Ok(settings)
    })
}
