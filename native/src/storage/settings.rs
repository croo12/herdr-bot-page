use crate::domain::{bot::BotPreferences, settings::AppSettings};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

pub(crate) struct Settings<'db> {
    db: &'db Connection,
}
impl<'db> Settings<'db> {
    pub(crate) fn new(db: &'db Connection) -> Self {
        Self { db }
    }
    fn record(&self) -> Result<Option<Value>> {
        Ok(self
            .db
            .query_row("SELECT data FROM config WHERE key='settings'", [], |row| {
                row.get(0)
            })
            .optional()?)
    }
    pub(crate) fn get(&self) -> Result<AppSettings> {
        Ok(self
            .record()?
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default())
    }
    pub(crate) fn save(&self, settings: &AppSettings) -> Result<()> {
        let mut record = match self.record()? {
            Some(Value::Object(fields)) => fields,
            _ => serde_json::Map::new(),
        };
        let Value::Object(fields) = serde_json::to_value(settings)? else {
            anyhow::bail!("settings must serialize to an object");
        };
        record.extend(fields);
        self.db.execute(
            "INSERT OR REPLACE INTO config VALUES('settings',?)",
            [Value::Object(record)],
        )?;
        Ok(())
    }
    pub(crate) fn bot_preferences(&self) -> Result<BotPreferences> {
        Ok(self
            .record()?
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default())
    }
}
