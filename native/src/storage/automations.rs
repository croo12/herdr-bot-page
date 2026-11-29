use super::{Events, MessageMetadata, Repositories};
use crate::domain::{id, message::Message, participant::Participant};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, Row};

pub(crate) struct Automation {
    pub id: String,
    pub chat: String,
    pub bot: String,
    pub prompt: String,
    pub next_at: Option<i64>,
    pub interval_minutes: Option<i64>,
    pub paused: bool,
}

pub(crate) struct AutomationRun {
    pub started: i64,
    pub entry: Option<String>,
    pub error: Option<String>,
}

pub(crate) struct Automations<'db>(&'db Connection);

impl<'db> Automations<'db> {
    pub(super) fn new(connection: &'db Connection) -> Self {
        Self(connection)
    }

    fn row(row: &Row<'_>) -> rusqlite::Result<Automation> {
        Ok(Automation {
            id: row.get(0)?,
            chat: row.get(1)?,
            bot: row.get(2)?,
            prompt: row.get(3)?,
            next_at: row.get(4)?,
            interval_minutes: row.get(5)?,
            paused: row.get(6)?,
        })
    }
    pub fn list(&self, chat: &str) -> Result<Vec<Automation>> {
        let mut query = self.0.prepare("SELECT id,chat,bot,prompt,next_at,interval_minutes,paused FROM automations WHERE chat=? ORDER BY rowid DESC")?;
        let rows = query.query_map([chat], Self::row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn history(&self, id: &str) -> Result<Vec<AutomationRun>> {
        let mut query = self.0.prepare("SELECT started,entry,error FROM automation_runs WHERE automation=? ORDER BY rowid DESC LIMIT 100")?;
        let rows = query.query_map([id], |row| {
            Ok(AutomationRun {
                started: row.get(0)?,
                entry: row.get(1)?,
                error: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    fn get(&self, id: &str) -> Result<Automation> {
        Ok(self.0.query_row(
            "SELECT id,chat,bot,prompt,next_at,interval_minutes,paused FROM automations WHERE id=?",
            [id],
            Self::row,
        )?)
    }
    pub fn due(&self, at: i64) -> Result<Vec<String>> {
        let mut query = self.0.prepare(
            "SELECT id FROM automations WHERE paused=0 AND next_at<=? ORDER BY next_at LIMIT 32",
        )?;
        let rows = query.query_map([at], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn pause(&self, id: &str, paused: bool) -> Result<()> {
        ensure!(
            self.0.execute(
                "UPDATE automations SET paused=? WHERE id=? AND next_at IS NOT NULL",
                params![paused, id]
            )? == 1,
            "invalid_automation: schedule is finished or missing"
        );
        Ok(())
    }
    pub fn delete(&self, id: &str) -> Result<()> {
        self.0.execute("DELETE FROM automations WHERE id=?", [id])?;
        Ok(())
    }
}

impl Repositories<'_> {
    fn accepts_automation(&self, chat: &str, bot: &str) -> Result<bool> {
        let channel = self.chats.snapshot(chat)?;
        Ok(channel.visible_to(&Participant::User) && !channel.archived() && channel.has_bot(bot))
    }
    pub fn create_automation(
        &self,
        chat: &str,
        bot: &str,
        prompt: &str,
        first_at: i64,
        interval_minutes: Option<i64>,
        at: i64,
    ) -> Result<String> {
        ensure!(
            self.accepts_automation(chat, bot)?,
            "invalid_automation: bot must belong to an active user conversation"
        );
        ensure!(
            !prompt.trim().is_empty() && prompt.len() <= 64_000,
            "invalid_automation: expected a prompt of up to 64000 bytes"
        );
        ensure!(
            first_at > at
                && first_at <= 253402300799999
                && interval_minutes.is_none_or(|minutes| (1..=525600).contains(&minutes)),
            "invalid_automation: invalid time or interval"
        );
        let id = id();
        self.automations.0.execute("INSERT INTO automations(id,chat,bot,prompt,next_at,interval_minutes) VALUES(?,?,?,?,?,?)",params![id,chat,bot,prompt.trim(),first_at,interval_minutes])?;
        Ok(id)
    }

    /// Record the dispatch, its single recipient and the next occurrence atomically.
    pub fn dispatch_automation(
        &self,
        id: &str,
        at: i64,
        manual: bool,
        user: &str,
        events: &mut Events,
    ) -> Result<()> {
        let schedule = self.automations.get(id)?;
        if !manual && (schedule.paused || schedule.next_at.is_none_or(|next| next > at)) {
            return Ok(());
        }
        let db = self.automations.0;
        if !self.accepts_automation(&schedule.chat, &schedule.bot)? {
            db.execute("INSERT INTO automation_runs(automation,started,error) VALUES(?,?,'recipient_unavailable')",params![id,at])?;
            db.execute("UPDATE automations SET paused=1 WHERE id=?", [id])?;
            return Ok(());
        }
        let message = Message::new(
            schedule.chat.as_str().into(),
            Participant::User,
            schedule.prompt.as_str(),
        );
        let metadata = MessageMetadata {
            scheduled_for: Some(&schedule.bot),
            ..MessageMetadata::default()
        };
        let entry = self.append_message(&message, user, &metadata, events)?;
        db.execute(
            "INSERT INTO inbox(bot,chat,seq,depth) VALUES(?,?,?,0)",
            params![schedule.bot, schedule.chat, entry.seq()],
        )?;
        db.execute(
            "INSERT INTO automation_runs(automation,started,entry) VALUES(?,?,?)",
            params![id, at, entry.id()?],
        )?;
        if !manual {
            let due = schedule.next_at.context("missing due time")?;
            // A sleeping machine catches up once and keeps the original cadence.
            let next = schedule.interval_minutes.map(|minutes| {
                let period = minutes * 60_000;
                due + ((at - due) / period + 1) * period
            });
            db.execute(
                "UPDATE automations SET next_at=? WHERE id=?",
                params![next, id],
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;
    use serde_json::json;

    #[test]
    fn overdue_schedule_dispatches_once_after_restart_only_to_the_assignee() -> Result<()> {
        let home = tempfile::tempdir()?;
        let id = Store::open(home.path(), |_| {})?.tx(|repos, _| {
            for bot in ["worker", "peer"] {
                repos
                    .chats
                    .save(&json!({"id":bot,"kind":"bot","name":bot}))?;
            }
            repos
                .chats
                .save(&json!({"id":"room","kind":"room","memberIds":["worker","peer"]}))?;
            repos.create_automation("room", "worker", "Review the build", 1_000, Some(5), 500)
        })?;
        let store = Store::open(home.path(), |_| {})?;
        store.tx(|repos, events| {
            let late = 901_100;
            repos.automations.pause(&id, true)?;
            assert!(repos.automations.due(late)?.is_empty());
            repos.automations.pause(&id, false)?;
            assert_eq!(repos.automations.due(late)?, [id.as_str()]);
            repos.dispatch_automation(&id, late, false, "Owner", events)?;
            repos.dispatch_automation(&id, late, false, "Owner", events)?;
            let runs = repos.automations.history(&id)?;
            assert_eq!(runs.len(), 1);
            assert_eq!(repos.automations.get(&id)?.next_at, Some(1_201_000));
            assert_eq!(
                repos.inbox.list("worker")?[0].message_id,
                runs[0].entry.as_deref().unwrap()
            );
            assert!(repos.inbox.list("peer")?.is_empty());
            repos
                .chats
                .save_room_members(repos.chats.snapshot("room")?, &["peer".into()])?;
            repos.dispatch_automation(&id, late, true, "Owner", events)?;
            assert!(repos.automations.get(&id)?.paused);
            assert_eq!(
                repos.automations.history(&id)?[0].error.as_deref(),
                Some("recipient_unavailable")
            );
            assert!(repos.inbox.list("peer")?.is_empty());
            Ok(())
        })
    }
}
