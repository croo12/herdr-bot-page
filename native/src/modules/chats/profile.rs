pub(crate) use crate::domain::chat::ProfileUpdate;
use crate::domain::participant::Participant;
use crate::{
    domain::bot::{Bot, BotId},
    storage::{ChatSnapshot, Store},
};
use anyhow::Result;

pub(crate) fn profile_for_pane(store: &Store, pane: &str) -> Result<ChatSnapshot> {
    store.tx(|repos, _| repos.chats.by_pane(pane))
}

impl ProfileUpdate {
    fn apply_to_bot(self, bot: &mut Bot) {
        if let Some(name) = self.name {
            bot.name = name;
        }
        if let Some(label) = self.label {
            bot.label = label;
        }
        if let Some(instruction) = self.instruction {
            bot.instruction = instruction;
        }
        if let Some(color) = self.avatar_color {
            bot.avatar_color = color;
        }
        if let Some(shape) = self.avatar_shape {
            bot.avatar_shape = shape;
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ProfileTarget<'a> {
    Chat(&'a str),
    Pane(&'a str),
}

pub(crate) fn update_profile(
    store: &Store,
    target: ProfileTarget,
    input: ProfileUpdate,
) -> Result<ChatSnapshot> {
    store.tx(|repos, events| {
        let id = match target {
            ProfileTarget::Pane(pane) => repos.bots.require_pane_owner(pane)?.as_str().to_owned(),
            ProfileTarget::Chat(id) => id.to_owned(),
        };
        let mut chat = repos.chats.snapshot(&id)?;
        anyhow::ensure!(
            chat.visible_to(&Participant::User),
            "invalid_args: not a participant"
        );
        if chat.is_bot() {
            let mut bot = repos.bots.get(&BotId::from(id.as_str()))?;
            input.apply_to_bot(&mut bot);
            return repos.update_bot_profile(&bot, events);
        }
        anyhow::ensure!(
            !chat.is_direct() || input.name.is_none(),
            "invalid_args: direct conversations use the other participant's name"
        );
        chat.apply_profile(input);
        repos.chats.save_snapshot(chat, events)
    })
}
