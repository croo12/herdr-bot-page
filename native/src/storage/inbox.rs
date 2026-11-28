use super::ChatSnapshot;
use crate::domain::ReplyDestination;
use crate::domain::{
    content, now, participant::Participant, ChatJob, DelegationUpdate, Delivery, MessageSource,
    TurnContext,
};
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

pub(crate) struct Inbox<'db>(&'db Connection);

impl<'db> Inbox<'db> {
    pub fn new(db: &'db Connection) -> Self {
        Self(db)
    }

    pub fn remember_origin(
        &self,
        chat: &str,
        message: &str,
        sender: &str,
        origin: &str,
        parent: Option<&str>,
    ) -> Result<()> {
        self.0.execute("INSERT INTO message_origins(chat,message,sender,origin_chat,origin_message) VALUES (?,?,?,?,?)",
            params![chat,message,sender,origin,parent])?;
        Ok(())
    }

    pub fn reply_destination(
        &self,
        chat: &str,
        question: &str,
        sender: &str,
    ) -> Result<Option<ReplyDestination>> {
        Ok(self.0.query_row("SELECT origin_chat,origin_message FROM message_origins WHERE chat=? AND message=? AND sender=?",
            params![chat,question,sender], |row| Ok(ReplyDestination { chat_id: row.get(0)?, message_id: row.get(1)? })).optional()?)
    }

    pub fn deliver(
        &self,
        chat: &ChatSnapshot,
        entry: &Value,
        source: MessageSource<'_>,
        depth: u8,
    ) -> Result<Vec<String>> {
        let mut recipients = Vec::new();
        let text = content(entry);
        let rich: Option<Value> = entry["richText"]
            .as_str()
            .and_then(|rich_text| serde_json::from_str(rich_text).ok());
        let chips: Vec<_> = rich
            .iter()
            .flat_map(|doc| doc["content"].as_array().into_iter().flatten())
            .flat_map(|block| block["content"].as_array().into_iter().flatten())
            .filter(|node| node["type"] == "mention")
            .map(|node| &node["attrs"])
            .collect();
        let (mentions, all, addressed) = if chips.is_empty() {
            let mentions: Vec<_> = text
                .split(|character: char| {
                    !(character.is_ascii_alphanumeric() || matches!(character, '@' | '-' | '_'))
                })
                .filter_map(|word| word.strip_prefix('@'))
                .collect();
            let all = mentions
                .iter()
                .any(|id| id.eq_ignore_ascii_case("everyone") || id.eq_ignore_ascii_case("all"));
            let addressed = chat.bot_ids().any(|id| mentions.contains(&id));
            (mentions, all, addressed)
        } else {
            let mentions = chips
                .iter()
                .filter_map(|attrs| attrs["id"].as_str())
                .collect();
            (
                mentions,
                chips.iter().any(|attrs| attrs["everyone"] == true),
                true,
            )
        };
        let room = chat.is_room();
        let broadcast = all || (!addressed && !matches!(source, MessageSource::Bot(_)));
        let reply_author = match (room, source, entry["replyTo"].as_str()) {
            (true, MessageSource::Bot(_), Some(parent_id)) => {
                let parent = super::Transcript::new(self.0).by_id(chat.id()?, parent_id)?;
                if parent["kind"] == "send-message" {
                    parent["author"]["id"].as_str().map(str::to_owned)
                } else {
                    None
                }
            }
            _ => None,
        };
        for member in chat.members()? {
            let Participant::Bot(bot) = member.participant else {
                continue;
            };
            if source.bot_id() == Some(bot.as_str()) {
                continue;
            }
            if room
                && !broadcast
                && reply_author.as_deref() != Some(bot.as_str())
                && !mentions.contains(&bot.as_str())
            {
                continue;
            }
            // A reply to a question must reach its sender even at the bot-to-bot depth limit.
            let depth = match (depth, entry["replyTo"].as_str()) {
                (3.., Some(question))
                    if self
                        .reply_destination(chat.id()?, question, bot.as_str())?
                        .is_some() =>
                {
                    2
                }
                _ => depth,
            };
            self.0.execute(
                "INSERT INTO inbox(bot,chat,seq,depth) VALUES(?,?,?,?)",
                params![
                    bot.as_str(),
                    member.channel_id.as_str(),
                    entry["seq"],
                    depth
                ],
            )?;
            recipients.push(String::from(bot));
        }
        Ok(recipients)
    }

    pub fn list(&self, bot: &str) -> Result<Vec<Value>> {
        let mut query = self.0.prepare("SELECT i.chat,e.data,i.state FROM inbox i JOIN entries e ON e.chat=i.chat AND e.seq=i.seq WHERE i.bot=? ORDER BY i.rowid")?;
        let rows = query.query_map([bot], |row| {
            let chat: String = row.get(0)?;
            let entry: Value = row.get(1)?;
            let state:String=row.get(2)?;
            Ok(json!({"chatId":chat,"messageId":entry["id"],"author":entry["author"],"text":content(&entry),"state":state}))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn ready_bots(&self) -> Result<Vec<String>> {
        let mut query = self.0.prepare(
            "SELECT DISTINCT bot FROM inbox WHERE state='pending' AND available<=? AND depth<=2",
        )?;
        let rows = query.query_map([now()], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn scheduled_chats(&self) -> Result<Vec<String>> {
        let mut query = self.0.prepare(
            "SELECT DISTINCT chat FROM inbox WHERE state IN ('queued','working')
             OR (state='pending' AND available<=? AND depth<=2)",
        )?;
        let rows = query.query_map([now()], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // Claim the oldest eligible message across this bot's subscriptions in the caller's transaction.
    pub fn reserve_next(&self, bot: &str) -> Result<Option<(String, ChatJob)>> {
        let row = self.0.query_row(
            "SELECT i.chat,i.seq,i.depth,e.data FROM inbox i JOIN entries e ON e.chat=i.chat AND e.seq=i.seq
             WHERE i.rowid=(SELECT rowid FROM inbox WHERE bot=? AND state='pending' AND depth<=2 ORDER BY rowid LIMIT 1)
               AND i.available<=?",
            params![bot, now()],
            |row| {
                let chat: String = row.get(0)?;
                let seq: i64 = row.get(1)?;
                let depth: u8 = row.get(2)?;
                let entry: Value = row.get(3)?;
                Ok((chat, seq, depth, entry))
            },
        ).optional()?;
        let Some((chat, seq, depth, entry)) = row else {
            return Ok(None);
        };
        self.0.execute(
            "UPDATE inbox SET state='queued' WHERE bot=? AND chat=? AND seq=?",
            params![bot, chat, seq],
        )?;
        let mut context = TurnContext::from_entry(&chat, &entry);
        if entry["kind"] == "send-message" {
            let channel = super::Chats::new(self.0).snapshot(&chat)?;
            context.requester = entry["author"]["id"]
                .as_str()
                .filter(|author| channel.has_bot(author) && *author != bot)
                .map(str::to_owned);
        }
        if let Some(question) = entry["replyTo"].as_str() {
            if let Some(destination) = self.reply_destination(&chat, question, bot)? {
                let origin = super::Chats::new(self.0).snapshot(&destination.chat_id)?;
                if !origin.archived() && origin.has_bot(bot) {
                    // The bot that supplied an answer is not the owner of the original request.
                    let request = destination
                        .message_id
                        .as_deref()
                        .map(|id| super::Transcript::new(self.0).by_id(&destination.chat_id, id))
                        .transpose()?;
                    context.requester = request
                        .as_ref()
                        .filter(|entry| entry["kind"] == "send-message")
                        .and_then(|entry| entry["author"]["id"].as_str())
                        .filter(|author| *author != bot && origin.has_bot(author))
                        .map(str::to_owned);
                    context.return_to = Some(Box::new(destination));
                }
            }
        }
        let job = ChatJob {
            delivery: Some(Delivery {
                bot: bot.into(),
                chat: chat.clone(),
                seq,
            }),
            context,
            seed: content(&entry).to_owned(),
            depth,
        };
        Ok(Some((chat, job)))
    }

    pub fn start(&self, delivery: &Delivery) -> Result<bool> {
        Ok(self.0.execute(
            "UPDATE inbox SET state='working' WHERE bot=? AND chat=? AND seq=? AND state='queued'",
            params![delivery.bot, delivery.chat, delivery.seq],
        )? == 1)
    }
    pub fn resolve(&self, bot: &str, message: &str, retry: bool) -> Result<Delivery> {
        let condition=" WHERE bot=? AND (chat,seq) IN (SELECT chat,seq FROM entries WHERE json_extract(data,'$.id')=?) AND state IN ('pending','unconfirmed')";
        let operation = if retry {
            "UPDATE inbox SET state='pending',available=0,last_error=NULL,depth=min(depth,2)"
        } else {
            "DELETE FROM inbox"
        };
        self.0
            .query_row(
                &format!("{operation}{condition} RETURNING chat,seq"),
                [bot, message],
                |row| {
                    Ok(Delivery {
                        bot: bot.into(),
                        chat: row.get(0)?,
                        seq: row.get(1)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| anyhow::anyhow!("invalid_args: no matching inactive delivery"))
    }
    pub fn delegation_progress(&self, delivery: &Delivery) -> Result<DelegationUpdate> {
        Ok(self.0.query_row(
            "SELECT count(*),count(*) FILTER (WHERE state='working')>0,
             max(CASE WHEN state='unconfirmed' THEN coalesce(last_error,'Delivery was not confirmed') ELSE last_error END)
             FROM inbox WHERE chat=? AND seq=?",
            params![delivery.chat, delivery.seq],
            |row| {
                let remaining: usize = row.get(0)?;
                let working: bool = row.get(1)?;
                let last_error: Option<String> = row.get(2)?;
                Ok(match (working, last_error, remaining) {
                    (true, last_error, _) => DelegationUpdate::Running { last_error },
                    (false, Some(error), _) => DelegationUpdate::Failed(error),
                    (false, None, 0) => DelegationUpdate::Completed,
                    (false, None, _) => DelegationUpdate::Queued,
                })
            },
        )?)
    }

    pub fn finish(&self, delivery: &Delivery) -> Result<()> {
        self.0.execute(
            "DELETE FROM inbox WHERE bot=? AND chat=? AND seq=?",
            params![delivery.bot, delivery.chat, delivery.seq],
        )?;
        Ok(())
    }
    pub fn release(&self, delivery: &Delivery, error: Option<&str>) -> Result<bool> {
        let report = if let Some(message) = error {
            self.0.execute("UPDATE inbox SET last_error=? WHERE bot=? AND chat=? AND seq=? AND last_error IS NOT ?",
                params![message,delivery.bot,delivery.chat,delivery.seq,message])? > 0
        } else {
            false
        };
        self.0.execute(
            "UPDATE inbox SET available=?,state=CASE state WHEN 'working' THEN 'unconfirmed' ELSE 'pending' END WHERE bot=? AND chat=? AND seq=? AND state IN ('queued','working')",
            params![now() + if error.is_some(){30_000}else{3_000}, delivery.bot, delivery.chat, delivery.seq],
        )?;
        Ok(report)
    }
    pub fn keep_members(&self, room: &str, members: &[String]) -> Result<()> {
        self.0.execute(
            "DELETE FROM inbox WHERE chat=? AND bot NOT IN (SELECT value FROM json_each(?))",
            params![room, serde_json::to_string(members)?],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;

    #[test]
    fn interleaved_questions_keep_private_reply_destinations_after_restart() -> Result<()> {
        let home = tempfile::tempdir()?;
        let store = Store::open(home.path(), |_| {})?;
        store.tx(|repos, events| {
            for id in ["alice", "bob"] {
                repos.chats.save(&json!({"kind":"bot","id":id,"name":id}))?;
            }
            for id in ["one", "two", "shared"] {
                repos.chats.save(&json!({"kind":"room","id":id,"memberIds":["alice","bob"]}))?;
            }
            for origin in ["one", "two"] {
                let question = repos.append_entry("shared",json!({"kind":"send-message","author":{"id":"alice"},"message":{"content":"Which tests?"}}),events)?;
                let id = question["id"].as_str().unwrap();
                repos.inbox.remember_origin("shared",id,"alice",origin,None)?;
                let reply = repos.append_entry("shared",json!({"kind":"send-message","author":{"id":"bob"},"replyTo":id,"message":{"content":"Library tests."}}),events)?;
                repos.inbox.deliver(&repos.chats.snapshot("shared")?, &reply, MessageSource::Bot("bob"), 3)?;
                assert!(repos.inbox.reply_destination("shared",id,"bob")?.is_none());
            }
            Ok(())
        })?;
        drop(store);
        Store::open(home.path(), |_| {})?.tx(|repos, _| {
            for origin in ["one", "two"] {
                let (chat, job) = repos.inbox.reserve_next("alice")?.unwrap();
                assert_eq!(chat, "shared");
                assert_eq!(job.context.return_to.unwrap().chat_id, origin);
                repos.inbox.finish(&job.delivery.unwrap())?;
            }
            Ok(())
        })
    }
}
