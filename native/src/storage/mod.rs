mod automations;
pub(crate) use automations::{Automation, AutomationRun};
mod bookmarks;
mod bots;
mod channel_members;
mod chat_snapshot;
mod chats;
pub(crate) use chat_snapshot::ChatSnapshot;
mod entries;
mod entry_snapshot;
pub(crate) use entry_snapshot::EntrySnapshot;
mod inbox;
mod messages;
pub(crate) use messages::MessageMetadata;
mod prompts;
mod reviews;
mod settings;
mod tasks;
mod transcript;

use anyhow::Result;
use bots::Bots;
pub(crate) use bots::{BotSession, RegisteredBot};
pub(crate) use chats::Chats;
use inbox::Inbox;
pub(crate) use inbox::InboxMessage;
use prompts::Prompts;
use reviews::Reviews;
pub(crate) use reviews::{AssignedReview, UnassignedReview};
use rusqlite::Connection;
#[cfg(test)]
use serde_json::Value;
use settings::Settings;
use std::{
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};
use tasks::Tasks;
use transcript::Transcript;

pub(crate) enum StoreChange {
    ChatChanged(ChatSnapshot),
    ChatListChanged(Vec<ChatSnapshot>),
    EntryAppended {
        chat_id: String,
        entry: EntrySnapshot,
    },
    EntryUpdated {
        chat_id: String,
        entry: EntrySnapshot,
    },
}

pub(crate) struct CommittedEvent {
    pub seq: u64,
    pub change: StoreChange,
}

/// Changes are published in insertion order only after their transaction commits.
#[derive(Default)]
pub(crate) struct Events {
    pending: Vec<StoreChange>,
}
pub(crate) struct Store {
    db: Database,
    sequence: AtomicU64,
    emit: Box<dyn Fn(CommittedEvent) + Send + Sync>,
}

impl Store {
    pub(crate) fn open(
        home: &Path,
        emit: impl Fn(CommittedEvent) + Send + Sync + 'static,
    ) -> Result<Self> {
        Ok(Self {
            db: Database::open(home)?,
            sequence: AtomicU64::new(0),
            emit: Box::new(emit),
        })
    }

    pub(crate) fn tx<Output>(
        &self,
        work: impl FnOnce(&Repositories, &mut Events) -> Result<Output>,
    ) -> Result<Output> {
        self.db.transaction(work, |events| {
            for change in events.pending {
                let seq = self.sequence.fetch_add(1, Ordering::Relaxed) + 1;
                (self.emit)(CommittedEvent { seq, change });
            }
        })
    }
}

pub(crate) struct Repositories<'db> {
    pub automations: automations::Automations<'db>,
    pub bots: Bots<'db>,
    pub inbox: Inbox<'db>,
    pub chats: Chats<'db>,
    pub settings: Settings<'db>,
    pub tasks: Tasks<'db>,
    pub transcript: Transcript<'db>,
    pub prompts: Prompts<'db>,
    pub reviews: Reviews<'db>,
}
struct Database(Mutex<Connection>);
impl Database {
    fn open(home: &Path) -> Result<Self> {
        let mut connection = Connection::open(home.join("chat.sqlite3"))?;
        connection.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;
    CREATE TABLE IF NOT EXISTS chats(id TEXT PRIMARY KEY, data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS bots(id TEXT PRIMARY KEY, data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS bot_requests(key TEXT PRIMARY KEY, bot TEXT NOT NULL REFERENCES bots(id) ON DELETE CASCADE);
    CREATE TABLE IF NOT EXISTS entries(chat TEXT REFERENCES chats(id) ON DELETE CASCADE, seq INTEGER, data TEXT NOT NULL, PRIMARY KEY(chat,seq));
    CREATE TABLE IF NOT EXISTS bookmarks(chat TEXT NOT NULL,seq INTEGER NOT NULL,PRIMARY KEY(chat,seq),FOREIGN KEY(chat,seq) REFERENCES entries(chat,seq) ON DELETE CASCADE);
    CREATE INDEX IF NOT EXISTS entry_replies ON entries(chat,json_extract(data,'$.replyTo'));
    CREATE UNIQUE INDEX IF NOT EXISTS direct_pair ON chats(json_extract(data,'$.directPair')) WHERE json_extract(data,'$.directPair') IS NOT NULL;
    CREATE TABLE IF NOT EXISTS config(key TEXT PRIMARY KEY,data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS inbox(
        bot TEXT NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
        chat TEXT NOT NULL, seq INTEGER NOT NULL, depth INTEGER NOT NULL,
        available INTEGER NOT NULL DEFAULT 0, state TEXT NOT NULL DEFAULT 'pending', last_error TEXT,
        PRIMARY KEY(bot,chat,seq), FOREIGN KEY(chat,seq) REFERENCES entries(chat,seq) ON DELETE CASCADE
    );
    CREATE INDEX IF NOT EXISTS inbox_ready ON inbox(available);
    CREATE TABLE IF NOT EXISTS peer_turns(
        bot TEXT PRIMARY KEY REFERENCES bots(id) ON DELETE CASCADE,
        pane TEXT NOT NULL, requester TEXT NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
        chat TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE, message TEXT NOT NULL
    );
    UPDATE inbox SET state='pending',available=0 WHERE state='queued';
    UPDATE inbox SET state='unconfirmed' WHERE state='working';
    CREATE INDEX IF NOT EXISTS room_tasks ON entries(chat,seq) WHERE json_type(data,'$.task')='object';
    CREATE TABLE IF NOT EXISTS requests(key TEXT PRIMARY KEY, chat TEXT REFERENCES chats(id) ON DELETE CASCADE);
    CREATE TABLE IF NOT EXISTS permission_reviews(
        ticket TEXT PRIMARY KEY, chat TEXT NOT NULL, seq INTEGER NOT NULL, signature TEXT NOT NULL,
        target TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
        reviewer TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE, pane TEXT NOT NULL,
        UNIQUE(chat,seq), FOREIGN KEY(chat,seq) REFERENCES entries(chat,seq) ON DELETE CASCADE
    );")?;
        if connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))? == 0 {
            let tx = connection.transaction()?;
            tx.execute_batch("PRAGMA defer_foreign_keys=ON;")?;
            tx.execute_batch(include_str!("separate_bots.sql"))?;
            tx.commit()?;
        }
        connection.execute_batch(include_str!("automations.sql"))?;
        connection.execute_batch(include_str!("user_channels.sql"))?;
        if connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))? == 1 {
            let tx = connection.transaction()?;
            tx.execute_batch(include_str!("message_origins.sql"))?;
            tx.commit()?;
        }
        if connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))? == 2 {
            let tx = connection.transaction()?;
            tx.execute_batch(include_str!("remove_delegation_cards.sql"))?;
            tx.commit()?;
        }
        connection.execute(
        "UPDATE chats SET data=json_set(data,'$.isRunning',json('false'),'$.currentActivity',null)
        WHERE json_extract(data,'$.isRunning')=1",
        [],
    )?;
        Ok(Self(Mutex::new(connection)))
    }
    fn transaction<Output>(
        &self,
        work: impl FnOnce(&Repositories<'_>, &mut Events) -> Result<Output>,
        publish: impl FnOnce(Events),
    ) -> Result<Output> {
        let mut db = self.0.lock().unwrap();
        let tx = db.transaction()?;
        let repositories = Repositories {
            automations: automations::Automations::new(&tx),
            bots: Bots::new(&tx),
            inbox: Inbox::new(&tx),
            chats: Chats::new(&tx),
            settings: Settings::new(&tx),
            tasks: Tasks::new(&tx),
            transcript: Transcript::new(&tx),
            prompts: Prompts::new(&tx),
            reviews: Reviews::new(&tx),
        };
        let mut events = Events::default();
        let result = work(&repositories, &mut events)?;
        tx.commit()?;
        // Hold the writer lock until these events have been published in commit order.
        publish(events);
        Ok(result)
    }
}

#[cfg(test)]
fn new_chat(id: &str, kind: &str, params: &Value) -> Value {
    chat_snapshot::chat_record(id, kind, params["name"].as_str(), params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::MessageSource;
    use serde_json::json;

    #[test]
    fn upgrades_bot_histories_without_replaying_them_and_preserves_review_tickets() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let old = Connection::open(dir.path().join("chat.sqlite3"))?;
        old.execute_batch("CREATE TABLE chats(id TEXT PRIMARY KEY,data TEXT NOT NULL);
        CREATE TABLE entries(chat TEXT REFERENCES chats(id),seq INTEGER,data TEXT NOT NULL,PRIMARY KEY(chat,seq));
        CREATE TABLE requests(key TEXT PRIMARY KEY,chat TEXT REFERENCES chats(id) ON DELETE CASCADE);
        CREATE TABLE permission_reviews(ticket TEXT PRIMARY KEY,chat TEXT,seq INTEGER,signature TEXT,target TEXT REFERENCES chats(id),reviewer TEXT REFERENCES chats(id),pane TEXT,FOREIGN KEY(chat,seq) REFERENCES entries(chat,seq));")?;
        for id in ["a", "b"] {
            let profile = new_chat(id, "bot", &json!({"name":id}));
            old.execute(
                "INSERT INTO chats VALUES(?,?)",
                rusqlite::params![id, profile],
            )?;
        }
        old.execute("INSERT INTO requests VALUES('create-a','a')", [])?;
        for (chat, author) in [("a", "a"), ("b", "a")] {
            old.execute(
                "INSERT INTO entries VALUES(?,1,?)",
                rusqlite::params![
                    chat,
                    json!({"id":"original","seq":1,"kind":"send-message","author":{"id":author}})
                ],
            )?;
        }
        old.execute(
            "INSERT INTO permission_reviews VALUES('t','b',1,'sig','b','a','p')",
            [],
        )?;
        drop(old);
        for _ in 0..2 {
            let db = Database::open(dir.path())?;
            db.transaction(
                |repos, events| {
                    let first = repos.chats.open_direct("a", None, events)?;
                    assert_eq!(first["id"], "history:a");
                    assert!(repos.transcript.contains("history:a", "original")?);
                    assert_eq!(repos.chats.get("history:b")?["archived"], true);
                    assert_ne!(
                        repos.chats.open_direct("b", None, events)?["id"],
                        "history:b"
                    );
                    assert!(repos.transcript.contains("history:b", "original")?);
                    assert!(repos.reviews.ticket_exists("t")?);
                    assert_eq!(
                        repos.bots.id_for_request("create-a")?,
                        Some(crate::domain::bot::BotId::from("a"))
                    );
                    assert!(repos.inbox.list("a")?.is_empty());
                    Ok(())
                },
                |_| {},
            )?;
            assert_eq!(
                db.0.lock().unwrap().query_row(
                    "SELECT count(*) FROM pragma_foreign_key_check",
                    [],
                    |row| row.get::<_, i64>(0)
                )?,
                0
            );
        }
        Ok(())
    }

    #[test]
    fn rich_mentions_route_to_stable_bot_ids_and_membership_removal_cancels_delivery() -> Result<()>
    {
        let dir = tempfile::tempdir()?;
        let db = Database::open(dir.path())?;
        db.transaction(|repos,events|{
            for bot in ["a","b"] {repos.chats.save(&new_chat(bot,"bot",&json!({"name":"같은 이름"})))?;}
            let room=new_chat("r","room",&json!({"memberIds":["a","b"]}));
            repos.chats.save(&room)?;
            let rich=json!({"content":[{"content":[{"type":"mention","attrs":{"id":"b","label":"같은 이름"}}]}]});
            let message=repos.append_entry("r",json!({"kind":"message","content":"@같은이름","richText":rich.to_string()}),events)?;
            repos.inbox.deliver(&ChatSnapshot(room),&message,MessageSource::User,0)?;
            assert!(repos.inbox.list("a")?.is_empty());
            assert_eq!(repos.inbox.list("b")?[0].message_id,message["id"].as_str().unwrap());
            repos.inbox.keep_members("r", &["a".to_owned()])?;
            assert!(repos.inbox.list("b")?.is_empty());
            Ok(())
        }, |_|{})
    }

    #[test]
    fn room_bot_replies_deliver_once_to_current_authors_and_mentions() -> Result<()> {
        let home = tempfile::tempdir()?;
        let db = Database::open(home.path())?;
        db.transaction(|repos, events| {
            for bot in ["alice","bob","carol"] {
                repos.chats.save(&new_chat(bot,"bot",&json!({"name":bot})))?;
            }
            let room = new_chat("room","room",&json!({"memberIds":["alice","bob","carol"]}));
            repos.chats.save(&room)?;
            let mut room = ChatSnapshot(room);
            let question = repos.append_entry("room",json!({"kind":"send-message","author":{"id":"alice"}}),events)?;
            let mut post = |room: &ChatSnapshot, parent: &Value, text: &str| -> Result<usize> {
                let reply = repos.append_entry("room",json!({"kind":"send-message","author":{"id":"bob"},"replyTo":parent,"message":{"type":"text","content":text}}),events)?;
                Ok(repos.inbox.deliver(room,&reply,MessageSource::Bot("bob"),2)?.len())
            };
            assert_eq!(post(&room,&question["id"],"@alice the build passed")?,1);
            assert_eq!(post(&room,&question["id"],"@carol please review")?,2);
            assert_eq!(post(&room,&Value::Null,"General update")?,0);
            let own_reply = json!(repos.inbox.list("alice")?[0].message_id);
            assert_eq!(post(&room,&own_reply,"Correction")?,0);
            room.set_bot_members(&["bob".into(),"carol".into()]);
            assert_eq!(post(&room,&question["id"],"Follow-up")?,0);
            assert_eq!(repos.inbox.list("alice")?.len(),2);
            assert_eq!(repos.inbox.list("carol")?.len(),1);
            assert!(repos.inbox.list("bob")?.is_empty());
            Ok(())
        }, |_| {})
    }

    #[test]
    fn migration_removes_finished_tracking_cards_and_preserves_conversations() -> Result<()> {
        let home = tempfile::tempdir()?;
        let store = Database::open(home.path())?;
        {
            let db = store.0.lock().unwrap();
            db.execute_batch(r#"
                INSERT INTO bots VALUES('alice','{"id":"alice"}');
                INSERT INTO chats VALUES('room','{"id":"room","lastReadSeq":1}'),
                    ('dm','{"id":"dm"}'), ('empty','{"id":"empty","lastReadSeq":9}');
                INSERT INTO entries VALUES
                    ('room',1,'{"id":"root","seq":1,"kind":"message","content":"Check the build"}'),
                    ('room',2,'{"id":"tracker","seq":2,"kind":"send-message","replyTo":"root","delegation":{"targetChatId":"dm","state":"completed"}}'),
                    ('room',3,'{"id":"nested","seq":3,"kind":"send-message","replyTo":"tracker","delegation":{"targetChatId":"dm","state":"failed"}}'),
                    ('room',4,'{"id":"answer","seq":4,"kind":"send-message","replyTo":"nested","message":{"content":"Build passed"},"delegationId":"tracker"}'),
                    ('room',5,'{"id":"last-card","seq":5,"kind":"send-message","delegation":{"targetChatId":"dm","state":"interrupted"}}'),
                    ('empty',1,'{"id":"only-card","seq":1,"kind":"send-message","delegation":{"targetChatId":"dm","state":"completed"}}'),
                    ('dm',1,'{"id":"question","seq":1,"kind":"send-message","author":{"id":"alice"},"delegatedFrom":{"chatId":"room","entryId":"tracker","rootId":"nested"}}'),
                    ('dm',2,'{"id":"same-chat","seq":2,"kind":"send-message","delegation":{"targetChatId":"dm","state":"completed"}}'),
                    ('dm',3,'{"id":"open","seq":3,"kind":"send-message","delegation":{"targetChatId":"room","state":"waiting"}}'),
                    ('dm',4,'{"id":"prompt","seq":4,"kind":"prompt","status":"pending","delegationId":"open"}'),
                    ('dm',5,'{"id":"task","seq":5,"kind":"send-message","task":{"status":"completed"},"delegation":{"targetChatId":"room","state":"completed"}}');
                INSERT INTO inbox(bot,chat,seq,depth) VALUES('alice','dm',3,1);
                DROP TABLE message_origins;
                PRAGMA user_version=1;
            "#)?;
        }
        drop(store);
        for _ in 0..2 {
            let store = Database::open(home.path())?;
            store.transaction(
                |repos, _| {
                    let answer = repos.transcript.by_id("room", "answer")?;
                    assert_eq!(answer["replyTo"], "root");
                    assert!(answer.get("delegationId").is_none());
                    for card in ["tracker", "nested", "last-card"] {
                        assert!(!repos.transcript.contains("room", card)?);
                    }
                    let room = repos.chats.get("room")?;
                    assert_eq!(room["lastMessageId"], "answer");
                    assert_eq!(room["lastMessagePreview"], "Build passed");
                    assert_eq!(room["unreadCount"], 1);
                    let empty = repos.chats.get("empty")?;
                    assert!(empty["lastMessageId"].is_null());
                    assert_eq!(empty["lastReadSeq"], 0);
                    assert_eq!(empty["hasUnread"], false);
                    for message in ["question", "same-chat", "open", "prompt", "task"] {
                        let entry = repos.transcript.by_id("dm", message)?;
                        for obsolete in ["delegation", "delegatedFrom", "delegationId"] {
                            assert!(entry.get(obsolete).is_none());
                        }
                    }
                    assert_eq!(repos.inbox.list("alice")?[0].message_id, "open");
                    let origin = repos
                        .inbox
                        .reply_destination("dm", "question", "alice")?
                        .unwrap();
                    assert_eq!(origin.chat_id, "room");
                    assert_eq!(origin.message_id.as_deref(), Some("root"));
                    Ok(())
                },
                |_| {},
            )?;
        }
        Ok(())
    }

    #[test]
    fn chat_and_request_commit_together_before_events_are_published() -> Result<()> {
        let home = tempfile::tempdir()?;
        let db = Database::open(home.path())?;
        let chat = json!({"id": "room-1", "kind": "room"});
        let request = "retry-1";
        let failed: Result<()> = db.transaction(
            |repos, events| {
                repos.chats.save(&chat)?;
                repos.chats.remember_request(request, "room-1")?;
                events
                    .pending
                    .push(StoreChange::ChatChanged(ChatSnapshot(chat.clone())));
                anyhow::bail!("abort transaction")
            },
            |_| panic!("published an event for a rolled-back chat"),
        );
        assert!(failed.is_err());
        db.transaction(
            |repos, events| {
                assert!(!repos.chats.contains_id("room-1")?);
                assert!(repos.chats.room_for_request(Some(request))?.is_none());
                repos.chats.save(&chat)?;
                repos.chats.remember_request(request, "room-1")?;
                events.pending.push(StoreChange::ChatChanged(ChatSnapshot(chat.clone())));
                Ok(())
            },
            |events| {
                assert!(matches!(events.pending.as_slice(), [StoreChange::ChatChanged(snapshot)] if snapshot.0 == chat));
                let reader = Database::open(home.path()).unwrap();
                reader
                    .transaction(
                        |repos, _| {
                            let recovered = repos.chats.room_for_request(Some(request))?.unwrap();
                            assert_eq!(recovered.0, chat);
                            Ok(())
                        },
                        |_| {},
                    )
                    .unwrap();
            },
        )
    }
}
