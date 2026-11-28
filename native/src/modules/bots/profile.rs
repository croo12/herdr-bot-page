use crate::{
    domain::bot::{AvatarColor, BotId},
    storage::{ChatSnapshot, Events, Repositories},
};
use anyhow::Result;

pub(crate) struct BotProfileUpdate {
    pub name: Option<String>,
    pub label: Option<String>,
    pub instruction: Option<String>,
    pub avatar_color: Option<Option<AvatarColor>>,
    pub avatar_shape: Option<Option<String>>,
}

pub(crate) fn update_profile(
    repos: &Repositories,
    events: &mut Events,
    bot_id: &BotId,
    update: BotProfileUpdate,
) -> Result<ChatSnapshot> {
    let mut bot = repos.bots.get(bot_id)?;
    if let Some(name) = update.name {
        bot.name = name;
    }
    if let Some(label) = update.label {
        bot.label = label;
    }
    if let Some(instruction) = update.instruction {
        bot.instruction = instruction;
    }
    if let Some(color) = update.avatar_color {
        bot.avatar_color = color;
    }
    if let Some(shape) = update.avatar_shape {
        bot.avatar_shape = shape;
    }
    repos.update_bot_profile(&bot, events)
}
