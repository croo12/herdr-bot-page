use crate::{
    domain::{
        bot::BotId, channel::ChannelScope, message::Message, participant::Participant,
        MessageSource,
    },
    storage::{ChatSnapshot, EntrySnapshot, MessageMetadata, Repositories, Store},
};
use anyhow::{bail, ensure, Result};
use serde::Serialize;

fn readable_chat(
    repos: &Repositories,
    id: &str,
    scope: ChannelScope,
    pane: Option<&str>,
) -> Result<ChatSnapshot> {
    let chat = repos.chats.snapshot(id)?;
    let pane = pane.filter(|pane| !pane.is_empty());
    let caller = pane
        .map(|pane| repos.bots.pane_owner(pane))
        .transpose()?
        .flatten();
    let bot = caller.as_ref().map(BotId::as_str);
    let chat = if chat.is_bot() {
        repos
            .chats
            .direct_snapshot(id, bot.filter(|other| *other != id))?
            .unwrap_or(chat)
    } else {
        chat
    };
    let can_read = match caller {
        Some(bot) => chat.visible_to(&Participant::Bot(bot)),
        None => {
            (scope == ChannelScope::Workspace && pane.is_none())
                || chat.visible_to(&Participant::User)
        }
    };
    ensure!(can_read, "invalid_args: not a participant");
    Ok(chat)
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TranscriptPage {
    entries: Vec<EntrySnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_before_seq: Option<i64>,
}
pub(crate) fn transcript_page(
    store: &Store,
    scope: ChannelScope,
    chat_id: &str,
    pane: Option<&str>,
    before: i64,
    limit: i64,
) -> Result<TranscriptPage> {
    store.tx(|repos, _| {
        let chat = readable_chat(repos, chat_id, scope, pane)?;
        let limit = limit.clamp(1, 1000);
        let mut entries = repos
            .transcript
            .page_entries(chat.id()?, before, limit + 1)?;
        let next_before_seq = if entries.len() > limit as usize {
            entries.remove(0);
            Some(entries[0].seq())
        } else {
            None
        };
        Ok(TranscriptPage {
            entries,
            next_before_seq,
        })
    })
}
pub(crate) fn transcript_thread(
    store: &Store,
    scope: ChannelScope,
    chat_id: &str,
    pane: Option<&str>,
    root: &str,
) -> Result<Vec<EntrySnapshot>> {
    store.tx(|repos, _| {
        let chat = readable_chat(repos, chat_id, scope, pane)?;
        repos.transcript.thread_entries(chat.id()?, root)
    })
}
pub(crate) fn react(
    store: &Store,
    chat_id: &str,
    pane: Option<&str>,
    entry_id: &str,
    emoji: &str,
) -> Result<EntrySnapshot> {
    store.tx(|repos, events| {
        let chat = readable_chat(repos, chat_id, ChannelScope::UserChannels, pane)?;
        let id = chat.id()?;
        let mut entry = repos.transcript.entry(id, entry_id)?;
        entry.toggle_reaction(emoji);
        repos.update(id, &entry, events)?;
        Ok(entry)
    })
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MessageHit {
    chat_id: String,
    chat_name: String,
    entry_id: String,
    role: &'static str,
    author: Option<String>,
    timestamp_ms: Option<u64>,
    snippet: String,
}
pub(crate) fn search_messages(
    store: &Store,
    scope: ChannelScope,
    query: &str,
    chat_id: Option<&str>,
) -> Result<Vec<MessageHit>> {
    let query = query.trim();
    let mut hits = Vec::new();
    if query.is_empty() {
        return Ok(hits);
    }
    let pattern = regex::RegexBuilder::new(&regex::escape(query))
        .case_insensitive(true)
        .build()?;
    store.tx(|repos, _| {
        repos
            .transcript
            .visit_chat_messages(scope, chat_id, |chat, entry| {
                let text = entry.content();
                if let Some(found) = pattern.find(text) {
                    let start = text[..found.start()]
                        .char_indices()
                        .rev()
                        .nth(59)
                        .map_or(0, |(offset, _)| offset);
                    hits.push(MessageHit {
                        chat_id: chat.id()?.to_owned(),
                        chat_name: chat.name().to_owned(),
                        entry_id: entry.id()?.to_owned(),
                        role: if entry.kind() == "message" {
                            "user"
                        } else {
                            "assistant"
                        },
                        author: entry.author_name().map(str::to_owned),
                        timestamp_ms: entry.timestamp(),
                        snippet: text[start..].chars().take(240).collect(),
                    });
                }
                Ok(hits.len() < 100)
            })
    })?;
    Ok(hits)
}
pub(crate) struct SendMessage<'a> {
    pub chat_id: &'a str,
    pub text: &'a str,
    pub paths: Vec<String>,
    pub nonce: Option<&'a str>,
    pub reply_to: Option<&'a str>,
    pub rich_text: Option<&'a str>,
}
pub(crate) fn send(
    store: &Store,
    user: &str,
    wake_bot: &dyn Fn(&str),
    input: &SendMessage<'_>,
) -> Result<String> {
    let mut text = input.text.to_owned();
    if !input.paths.is_empty() {
        text.push_str("\n\n");
        text += &input
            .paths
            .iter()
            .map(|path| format!("(attached: {path})"))
            .collect::<Vec<_>>()
            .join("\n");
    }
    if text.trim().is_empty() {
        bail!("invalid_args: message is empty");
    }
    let (entry, recipients) = store.tx(|repos, events| {
        let mut chat = repos.chats.snapshot(input.chat_id)?;
        if chat.is_bot() {
            chat = repos
                .chats
                .open_direct_snapshot(input.chat_id, None, events)?;
        }
        ensure!(
            chat.visible_to(&Participant::User),
            "invalid_args: user is not a participant"
        );
        ensure!(!chat.archived(), "invalid_args: archived conversation");
        let chat_id = chat.id()?;
        if let Some(nonce) = input.nonce {
            if let Some(existing) = repos.transcript.existing_message(chat_id, nonce)? {
                return Ok((existing, Vec::new()));
            }
        }
        let message = Message::new(chat_id.into(), Participant::User, text);
        let metadata = MessageMetadata {
            reply_to: input.reply_to,
            client_nonce: input.nonce,
            rich_text: input.rich_text,
            ..Default::default()
        };
        let entry = repos.append_message(&message, user, &metadata, events)?;
        let recipients = repos.deliver(&chat, &entry, MessageSource::User, 0)?;
        Ok((entry, recipients))
    })?;
    for bot in recipients {
        wake_bot(&bot);
    }
    Ok(entry.id()?.to_owned())
}
