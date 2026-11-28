use super::bot::BotId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Participant {
    User,
    Bot(BotId),
}
