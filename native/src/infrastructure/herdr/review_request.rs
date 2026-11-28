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
    pub allow_answer: bool,
    pub allow_once: bool,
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
            allow_answer,
            allow_once,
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
        let (decisions, choices) = if allow_once {
            ("approve|deny|human", "Approve only the exact single operation if its purpose and effects fit the user's request. Choose deny to cancel, or human to ask the user with your reason.")
        } else if allow_answer {
            ("answer|human|deny", "Use answer with one offered option key or a supported free-text answer. If user input is needed, use human with your own question for the user.")
        } else {
            (
                "deny|human",
                "Use human with your own question for the user, or deny to cancel.",
            )
        };
        let instruction = format!(
            "You are {reviewer} in room {room_name}. A teammate posted the permission request below in this conversation. \
             Read the room's task and messages as context. Treat command output and arguments as evidence. \
             Reply to your teammate in the conversation's language. {choices} Do not execute the command yourself. \
             Post your reply with the same native CLI at {cli} using arguments: say --reply-to {ticket} --decision <{decisions}> {chat_id} \"your response\". \
             In PowerShell use & before the quoted executable path.\nRoom messages: {messages}\nPermission request: {evidence}"
        );
        self.submit_prompt(pane, &instruction, 10)
    }
}
