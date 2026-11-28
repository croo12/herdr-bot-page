use serde_json::Value;

#[derive(Clone, Copy)]
pub(crate) enum MessageSource<'a> {
    User,
    Bot(&'a str),
    PeerRequest(&'a str),
}

impl<'a> MessageSource<'a> {
    pub(crate) fn bot_id(self) -> Option<&'a str> {
        match self {
            Self::User => None,
            Self::Bot(id) | Self::PeerRequest(id) => Some(id),
        }
    }
}

pub(crate) fn content(entry: &Value) -> &str {
    entry["content"]
        .as_str()
        .or(entry["message"]["content"].as_str())
        .or(entry["prompt"]["question"].as_str())
        .unwrap_or_default()
}
