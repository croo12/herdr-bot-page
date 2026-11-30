use crate::domain::channel::ChannelScope;
use crate::domain::participant::Participant;
use crate::storage::{ChatSnapshot, Store};
use anyhow::{ensure, Result};

#[derive(Clone, Copy)]
pub(crate) enum ChatEdit {
    Hidden(bool),
    Notifications(bool),
    Read(i64),
    Unread(bool),
}

pub(crate) fn find_chats(
    store: &Store,
    scope: ChannelScope,
    query: &str,
) -> Result<Vec<ChatSnapshot>> {
    let query = query.to_lowercase();
    store.tx(|repos, _| {
        Ok(repos
            .chats
            .visible_snapshots(scope)?
            .into_iter()
            .filter(|chat| {
                [chat.name(), chat.description()]
                    .iter()
                    .any(|text| text.to_lowercase().contains(&query))
            })
            .collect())
    })
}

pub(crate) fn edit_chat(
    store: &Store,
    scope: ChannelScope,
    id: &str,
    edit: ChatEdit,
) -> Result<ChatSnapshot> {
    store.tx(|repos, events| {
        let mut chat = repos.chats.snapshot(id)?;
        ensure!(
            scope == ChannelScope::Workspace || chat.visible_to(&Participant::User),
            "invalid_args: not a participant"
        );
        match edit {
            ChatEdit::Hidden(hidden) => chat.set_hidden(hidden),
            ChatEdit::Notifications(enabled) => chat.set_notifications(enabled),
            ChatEdit::Read(_) | ChatEdit::Unread(_) => {
                let latest = repos.transcript.latest_seq(id)?;
                let through = if let ChatEdit::Read(seq) = edit {
                    ensure!(seq >= 0, "invalid_args: invalid sequence");
                    seq.clamp(chat.last_read().min(latest), latest)
                } else {
                    latest
                };
                let count = repos.transcript.unread_after(id, through)?;
                chat.update_read(through, matches!(edit, ChatEdit::Unread(true)), count);
            }
        }
        repos.chats.save_snapshot(chat, events)
    })
}
