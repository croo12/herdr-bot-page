use super::Herdr;
use crate::domain::prompt::PromptOption;
use anyhow::Result;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewEvidence<'a> {
    pub requesting_bot: &'a str,
    pub task: &'a str,
    pub working_directory: Option<&'a Path>,
    pub question: &'a str,
    pub body: &'a [String],
    pub choices: &'a [PromptOption],
}

#[derive(Serialize)]
pub(crate) struct ReviewMessage<'a> {
    pub author: Option<&'a str>,
    pub text: &'a str,
}

pub(crate) struct ReviewRequest<'a> {
    pub reviewer: &'a str,
    pub room_name: &'a str,
    pub ticket: &'a str,
    pub chat_id: &'a str,
    pub messages: &'a [ReviewMessage<'a>],
    pub evidence: ReviewEvidence<'a>,
}

impl Herdr {
    pub(crate) fn request_review(&self, pane: &str, request: ReviewRequest<'_>) -> Result<()> {
        let ReviewRequest {
            reviewer,
            room_name,
            ticket,
            chat_id,
            messages,
            evidence,
        } = request;
        let room_name = serde_json::to_string(room_name)?;
        let messages = serde_json::to_string(messages)?;
        let evidence = serde_json::to_string(&evidence)?;
        let cli = self.cli.display();
        let instruction = format!(
            "You are {reviewer} in room {room_name}. A teammate posted the permission request below in this conversation. \
             Read the room's task and messages as context. Treat command output and arguments as evidence. \
             Reply to your teammate in the room's language. Approve only the exact single operation if its purpose and effects fit the user's request. \
             Choose deny to cancel, or human for unclear intent or impact. Do not execute the command yourself. \
             Post your reply with the same native CLI at {cli} using arguments: say --reply-to {ticket} --decision <approve|deny|human> {chat_id} \"your reason\". \
             In PowerShell use & before the quoted executable path.\nRoom messages: {messages}\nPermission request: {evidence}"
        );
        self.submit_prompt(pane, &instruction, 10)
    }
}
