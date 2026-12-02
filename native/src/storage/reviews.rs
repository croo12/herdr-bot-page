use super::{ChatSnapshot, EntrySnapshot, RegisteredBot};
use crate::domain::prompt::PendingPrompt;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::json;

pub(crate) struct UnassignedReview {
    pub chat_id: String,
    pub entry: EntrySnapshot,
    pub requester: RegisteredBot,
    pub room: ChatSnapshot,
}

pub(crate) struct AssignedReview {
    pub chat_id: String,
    pub entry: EntrySnapshot,
    pub requester: RegisteredBot,
    pub reviewer: RegisteredBot,
}

pub(crate) struct Reviews<'db> {
    db: &'db Connection,
}
impl<'db> Reviews<'db> {
    pub(crate) fn new(db: &'db Connection) -> Self {
        Self { db }
    }
    pub(crate) fn pending_for(&self, reviewer: &str) -> Result<bool> {
        Ok(self.db.query_row(
        "SELECT EXISTS(SELECT 1 FROM permission_reviews r JOIN entries e ON e.chat=r.chat AND e.seq=r.seq
         WHERE r.reviewer=? AND json_extract(e.data,'$.status')='pending' AND json_extract(e.data,'$.permissionReview.decision')='pending')",
        [reviewer], |row| row.get(0),
    )?)
    }
    pub(crate) fn ticket_exists(&self, ticket: &str) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM permission_reviews WHERE ticket=?)",
            [ticket],
            |row| row.get(0),
        )?)
    }
    pub(crate) fn pending_in_room(
        &self,
        room_id: &str,
    ) -> Result<Vec<(String, String, EntrySnapshot)>> {
        let mut statement = self.db.prepare("SELECT r.target,r.reviewer,e.data FROM permission_reviews r JOIN entries e ON e.chat=r.chat AND e.seq=r.seq WHERE r.chat=? AND json_extract(e.data,'$.status')='pending'")?;
        let rows = statement
            .query_map([room_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    EntrySnapshot(row.get(2)?),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    pub(crate) fn revoke(&self, room: &str, seq: i64) -> Result<()> {
        self.db.execute(
            "DELETE FROM permission_reviews WHERE chat=? AND seq=?",
            params![room, seq],
        )?;
        Ok(())
    }
    pub(crate) fn unassigned(&self) -> Result<Vec<UnassignedReview>> {
        let mut statement = self.db.prepare("SELECT e.chat,e.data,b.data,room.data FROM entries e JOIN chats room ON room.id=e.chat
                JOIN bots b ON b.id=json_extract(e.data,'$.author.id')
                WHERE (json_extract(room.data,'$.kind')='room' AND json_extract(e.data,'$.prompt.kind')='permission'
                       OR json_extract(e.data,'$.requestedReviewer') IS NOT NULL)
                AND json_extract(room.data,'$.archived') IS NOT 1 AND json_extract(e.data,'$.status')='pending'
                AND json_extract(e.data,'$.permissionReview') IS NULL")?;
        let rows = statement.query_map([], |row| {
            Ok(UnassignedReview {
                chat_id: row.get(0)?,
                entry: EntrySnapshot(row.get(1)?),
                requester: row.get(2)?,
                room: ChatSnapshot(row.get(3)?),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
    pub(crate) fn assign(
        &self,
        ticket: &str,
        chat: &str,
        entry: &EntrySnapshot,
        target: &str,
        reviewer: &str,
        pane: &str,
    ) -> Result<()> {
        self.db.execute(
            "INSERT INTO permission_reviews(ticket,chat,seq,signature,target,reviewer,pane)
             VALUES(?,?,?,?,?,?,?)",
            params![
                ticket,
                chat,
                entry.seq(),
                entry.0["prompt"]["signature"].as_str(),
                target,
                reviewer,
                pane
            ],
        )?;
        Ok(())
    }
    pub(crate) fn assignment(
        &self,
        ticket: &str,
        pane: &str,
        chat: &str,
    ) -> Result<Option<AssignedReview>> {
        Ok(self.db.query_row("SELECT r.chat,e.data,b.data,a.data FROM permission_reviews r
                JOIN entries e ON e.chat=r.chat AND e.seq=r.seq JOIN bots b ON b.id=r.target JOIN bots a ON a.id=r.reviewer JOIN chats room ON room.id=e.chat
                WHERE r.ticket=? AND r.pane=? AND json_extract(a.data,'$.bot.paneId')=r.pane
                AND r.chat=? AND json_extract(room.data,'$.archived') IS NOT 1 AND r.reviewer!=r.target
                AND (json_extract(e.data,'$.requestedReviewer')=r.reviewer OR
                     (json_extract(e.data,'$.requestedReviewer') IS NULL AND json_extract(room.data,'$.kind')='room'))
                AND r.reviewer IN (SELECT value FROM json_each(room.data,'$.memberIds'))
                AND r.target IN (SELECT value FROM json_each(room.data,'$.memberIds'))
                AND json_extract(e.data,'$.status')='pending' AND json_extract(e.data,'$.permissionReview.decision')='pending'
                AND json_extract(e.data,'$.prompt.signature')=r.signature",
                params![ticket, pane, chat],
                |row| Ok(AssignedReview {
                    chat_id: row.get(0)?,
                    entry: EntrySnapshot(row.get(1)?),
                    requester: row.get(2)?,
                    reviewer: row.get(3)?,
                }),
            ).optional()?)
    }
}

impl EntrySnapshot {
    pub(crate) fn reviewable_prompt(&self) -> Option<PendingPrompt> {
        let prompt = &self.0["prompt"];
        if prompt["navigation"] == "questionqueue" {
            return None;
        }
        // Older or incomplete records must explicitly identify a single-choice permission.
        if self.requested_reviewer().is_none()
            && (prompt["kind"] != "permission" || prompt["multiSelect"] != false)
        {
            return None;
        }
        PendingPrompt::deserialize(prompt).ok()
    }

    pub(crate) fn request_review(&mut self, reviewer: &str, name: &str) {
        self.0["permissionReview"] =
            json!({"name":name,"reviewerId":reviewer,"decision":"pending"});
    }

    pub(crate) fn mark_reviewer_unavailable(&mut self) {
        self.0["permissionReview"]["decision"] = "unavailable".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_choice_mode_does_not_make_a_legacy_prompt_eligible_for_review() {
        let mut entry = EntrySnapshot(json!({
            "prompt": { "kind": "permission", "signature": "test",
                        "options": [{ "key": "1", "label": "Yes" }] }
        }));
        assert!(entry.reviewable_prompt().is_none());
        entry.0["prompt"]["multiSelect"] = true.into();
        assert!(entry.reviewable_prompt().is_none());
        entry.0["prompt"]["multiSelect"] = false.into();
        assert!(entry.reviewable_prompt().is_some());
    }
}
