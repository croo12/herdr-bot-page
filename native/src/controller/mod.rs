mod automations;
mod create_bot;
mod create_room;
mod events;
pub mod ipc;
mod profile;
mod relaunch_bot;
use crate::modules::{bots, chats, prompts, rooms, settings, tasks, transcript, turns};
use crate::{
    domain::{bot::BotId, channel::ChannelScope, need, string_field, ChatJob},
    infrastructure::{herdr, paths, request_log::RequestLog, AgentSessions},
    modules::{chats::ChatEdit, turns::AgentAction},
    storage::Store,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::time::Instant;

impl From<turns::ActionResult> for Value {
    fn from(result: turns::ActionResult) -> Self {
        match result {
            turns::ActionResult::Passed => json!({ "passed": true }),
            turns::ActionResult::Posted { chat_id, entry_id } => {
                json!({ "chatId": chat_id, "entryId": entry_id })
            }
        }
    }
}

impl From<crate::storage::InboxMessage> for Value {
    fn from(item: crate::storage::InboxMessage) -> Self {
        let author = item.author.map(|author| {
            let mut fields = json!({"id": author.id});
            if let Some(name) = author.name {
                fields["name"] = name.into();
            }
            fields
        });
        json!({"chatId": item.chat_id, "messageId": item.message_id, "author": author,
               "text": item.text, "state": item.state})
    }
}

fn optional_text<'a>(params: &'a Value, key: &str) -> Result<Option<&'a str>> {
    match &params[key] {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text)),
        _ => bail!("invalid_args: expected string {key}"),
    }
}

fn field<T: serde::de::DeserializeOwned>(params: &Value, key: &str) -> Result<Option<T>> {
    params
        .get(key)
        .map(T::deserialize)
        .transpose()
        .with_context(|| format!("invalid_args: invalid {key}"))
}

#[derive(Clone, Copy)]
pub(crate) enum Source {
    Desktop,
    Ipc,
}

pub(crate) struct Controller<'a> {
    pub store: &'a Store,
    pub sessions: &'a AgentSessions,
    pub user: &'a str,
    pub request_log: &'a RequestLog,
    pub wake_bot: &'a dyn Fn(&str),
    pub enqueue_greeting: &'a dyn Fn(&str, &str, ChatJob),
}
impl Controller<'_> {
    pub(crate) fn call_from(&self, source: Source, method: &str, params: Value) -> Result<Value> {
        let start = Instant::now();
        let result = self.dispatch(source, method, params);
        let elapsed = start.elapsed();
        let source = match source {
            Source::Desktop => "desktop",
            Source::Ipc => "ipc",
        };
        let message = result.as_ref().err().map(|error| format!("{error:#}"));
        let code = message.as_deref().map(error_code);
        // Unknown method names can contain arbitrary input.
        let method = if code == Some("unknown_method") {
            "<unknown>"
        } else {
            method
        };
        self.request_log.record(source, method, elapsed, code);
        result
    }

    fn action_input(params: &Value) -> Result<turns::ActionInput<'_>> {
        let reply_to = optional_text(params, "replyTo")?;
        anyhow::ensure!(
            reply_to.is_none_or(|text| !text.trim().is_empty()),
            "invalid_args: missing replyTo"
        );
        Ok(turns::ActionInput {
            pane: need(params, "paneId")?,
            chat_id: need(params, "chatId")?,
            text: params["text"].as_str(),
            reply_to,
        })
    }

    fn agent_action(&self, action: AgentAction, params: &Value) -> Result<Value> {
        let input = Self::action_input(params)?;
        let result = turns::agent_action(self.store, self.sessions, self.wake_bot, action, &input)?;
        Ok(result.into())
    }

    fn bot_profile_response(&self, bot_id: &BotId) -> Result<Value> {
        let profile = self
            .store
            .tx(|repos, _| repos.chats.snapshot(bot_id.as_str()))?;
        Ok(json!({"chat": profile}))
    }

    fn dispatch(&self, source: Source, method: &str, params: Value) -> Result<Value> {
        let channel_scope = match source {
            Source::Desktop => ChannelScope::Workspace,
            Source::Ipc => ChannelScope::UserChannels,
        };
        if matches!(source, Source::Ipc)
            && matches!(
                method,
                "prompt.answer"
                    | "prompt.pendingLocations"
                    | "bookmark.list"
                    | "bookmark.set"
                    | "task.track"
                    | "task.assign"
                    | "task.setStatus"
                    | "task.run"
                    | "task.pause"
            )
        {
            bail!("invalid_args: this action requires the desktop app");
        }
        if method.starts_with("automation.")
            || method == "bot.workspaceChanges"
            || method == "chat.sentPrompts"
        {
            anyhow::ensure!(
                matches!(source, Source::Desktop),
                "invalid_args: this action requires the desktop app"
            );
            if method == "bot.workspaceChanges" {
                let bot_id = BotId::from(need(&params, "botId")?);
                let directory = self
                    .store
                    .tx(|repos, _| Ok(repos.bots.get(&bot_id)?.working_directory))?
                    .context("bot has no workspace")?;
                return Ok(crate::infrastructure::git::changes(&directory)?.into());
            }
            if method == "chat.sentPrompts" {
                return self.store.tx(|repos, _| {
                    Ok(json!(repos.transcript.sent_prompts(
                        need(&params, "chatId")?,
                        params["beforeSeq"].as_i64().unwrap_or(i64::MAX)
                    )?))
                });
            }
            return self.automation(method, &params);
        }
        match method {
            "prompt.pendingLocations" => self.store.tx(|repos,_| {
              let locations=repos.prompts.visible_pending()?.into_iter().map(|prompt|json!({"chatId":prompt.chat_id,"entryId":prompt.entry_id,"question":prompt.question,"botName":prompt.bot_name})).collect::<Vec<_>>();
              Ok(json!(locations))
            }),
            "bookmark.list" => self.store.tx(|repos,_| {
                let bookmarks=repos.transcript.bookmarks()?.into_iter().map(|item|json!({"chatId":item.chat_id,"entryId":item.entry_id,"preview":item.preview})).collect::<Vec<_>>();
                Ok(json!(bookmarks))
            }),
            "bookmark.set" => self.store.tx(|repos,_| {
                repos.transcript.set_bookmark(need(&params,"chatId")?,need(&params,"entryId")?,params["saved"].as_bool().context("invalid_args: expected saved")?)?;
                Ok(Value::Null)
            }),
            "identity.get" => Ok(json!({"userName":self.user})),
            "host.status" => self.store.tx(|repos, _| {
                Ok(json!({
                    "home": self.sessions.herdr.home,
                    "session": self.sessions.herdr.session,
                    "bots": repos.bots.count()?,
                    "rooms": repos.chats.room_count()?,
                    "runningChatIds": repos.chats.running_ids()?,
                }))
            }),
            "directory.list" => paths::directory(string_field(&params, "path")),
            "settings.get" => Ok(json!(settings::get_settings(self.store)?)),
            "settings.update" => {
                let update = crate::domain::settings::SettingsUpdate {
                    default_working_folder: field(&params, "defaultWorkingFolder")?,
                    default_provider: field(&params, "defaultProvider")?,
                    default_permission_mode: field(&params, "defaultPermissionMode")?,
                    terminal: field(&params, "terminal")?,
                };
                Ok(json!(settings::update_settings(self.store, update)?))
            }
            "bot.defaults" => {
                let defaults = bots::load_defaults(self.store)?;
                Ok(json!({
                    "cwd": defaults.working_directory,
                    "provider": defaults.provider,
                    "permissionMode": defaults.permission_mode,
                    "homeDir": dirs::home_dir(),
                }))
            }
            "chat.openDirect" => self.store.tx(|repos, events| {
                let peer = if let Some(pane) = params["paneId"]
                    .as_str()
                    .filter(|pane_id| !pane_id.is_empty())
                {
                    Some(repos.bots.require_pane_owner(pane)?)
                } else {
                    None
                };
                let direct = repos.chats.open_direct_snapshot(
                    need(&params, "botId")?,
                    peer.as_ref().map(BotId::as_str),
                    events,
                )?;
                Ok(json!(direct))
            }),
            "cli.inbox" => self.store.tx(|repos, _| {
                let bot = repos.bots.require_pane_owner(need(&params, "paneId")?)?;
                let id = bot.as_str();
                if let Some(message) = params["ack"].as_str() {
                    repos.inbox.resolve(id, message, false)?;
                }
                if let Some(message) = params["retry"].as_str() {
                    repos.inbox.resolve(id, message, true)?;
                }
                Ok(Value::Array(
                    repos.inbox.list(id)?.into_iter().map(Value::from).collect(),
                ))
            }),
            "chat.list" | "chat.search" => Ok(json!(chats::find_chats(
                self.store,
                channel_scope,
                string_field(&params, "query")
            )?)),
            "chat.updateProfile" => Ok(json!(profile::update_chat(
                self.store,
                need(&params, "chatId")?,
                &params,
            )?)),
            "chat.setHidden" | "chat.setNotifyOnUpdates" | "chat.markRead" | "chat.setUnread" => {
                let boolean = |key: &str| {
                    params[key]
                        .as_bool()
                        .ok_or_else(|| anyhow::anyhow!("invalid_args: expected boolean {key}"))
                };
                let edit = match method {
                    "chat.setHidden" => ChatEdit::Hidden(boolean("isHidden")?),
                    "chat.setNotifyOnUpdates" => ChatEdit::Notifications(boolean("isEnabled")?),
                    "chat.markRead" => ChatEdit::Read(
                        params["throughSeq"]
                            .as_i64()
                            .context("invalid_args: invalid sequence")?,
                    ),
                    _ => ChatEdit::Unread(boolean("isUnread")?),
                };
                let chat = chats::edit_chat(self.store, channel_scope, need(&params, "chatId")?, edit)?;
                if matches!(edit, ChatEdit::Read(_)) {
                    Ok(json!({"lastReadSeq":chat.last_read()}))
                } else {
                    Ok(json!(chat))
                }
            }
            "chat.delete" => crate::application::delete_chats(self.store, self.sessions, &params),
            "room.create" => {
                let request: create_room::CreateRoomRequest = serde_json::from_value(params)
                    .context("invalid_args: invalid room creation request")?;
                let chat = rooms::create_room(self.store, request.into())?;
                Ok(json!({ "chat": chat }))
            }
            "room.setMembers" => {
                crate::application::set_members(self.store, self.sessions, &params)
            }
            "transcript.page" => {
                let page = transcript::transcript_page(
                    self.store,
                    channel_scope,
                    need(&params, "chatId")?,
                    params["paneId"].as_str(),
                    params["beforeSeq"].as_i64().unwrap_or(i64::MAX),
                    params["limit"].as_i64().unwrap_or(200),
                )?;
                Ok(serde_json::to_value(page)?)
            }
            "transcript.thread" => {
                let entries = transcript::transcript_thread(
                    self.store,
                    channel_scope,
                    need(&params, "chatId")?,
                    params["paneId"].as_str(),
                    need(&params, "rootId")?,
                )?;
                Ok(json!({ "entries": entries }))
            }
            "message.search" => Ok(json!(transcript::search_messages(
                self.store,
                channel_scope,
                string_field(&params, "query"), params["chatId"].as_str()
            )?)),
            "message.react" => {
                let entry = transcript::react(
                    self.store,
                    need(&params, "chatId")?,
                    params["paneId"].as_str(),
                    need(&params, "entryId")?,
                    need(&params, "emoji")?,
                )?;
                Ok(json!({ "entry": entry }))
            }
            "task.track" => {
                let entry = tasks::track(
                    self.store,
                    need(&params, "chatId")?,
                    need(&params, "entryId")?,
                    optional_text(&params, "assigneeId")?,
                    need(&params, "criteria")?,
                )?;
                Ok(serde_json::to_value(entry)?)
            }
            "task.assign" => {
                anyhow::ensure!(
                    params.get("assigneeId").is_some(),
                    "invalid_args: missing assigneeId"
                );
                let entry = tasks::assign(
                    self.store,
                    need(&params, "chatId")?,
                    need(&params, "entryId")?,
                    optional_text(&params, "assigneeId")?,
                    optional_text(&params, "previousAssigneeId")?,
                    optional_text(&params, "version")?,
                )?;
                Ok(serde_json::to_value(entry)?)
            }
            "task.setStatus" => {
                let entry = tasks::set_status(
                    self.store,
                    need(&params, "chatId")?,
                    need(&params, "entryId")?,
                    field(&params, "status")?.context("invalid_args: missing status")?,
                    field(&params, "previousStatus")?
                        .context("invalid_args: missing previousStatus")?,
                )?;
                Ok(serde_json::to_value(entry)?)
            }
            "task.list" => Ok(serde_json::to_value(tasks::list(
                self.store,
                need(&params, "chatId")?,
            )?)?),
            "task.run" | "task.pause" => {
                let action = if method == "task.pause" {
                    tasks::TaskControl::Pause
                } else {
                    tasks::TaskControl::Run {
                        assignee: need(&params, "assigneeId")
                            .context("invalid_args: select the current assigned bot")?,
                    }
                };
                let entry = tasks::control(
                    self.store,
                    need(&params, "chatId")?,
                    need(&params, "entryId")?,
                    optional_text(&params, "version")?,
                    action,
                )?;
                Ok(serde_json::to_value(entry)?)
            }
            "cli.taskReport" => {
                let report = tasks::StepReport {
                    room: need(&params, "chatId")?,
                    entry_id: need(&params, "entryId")?,
                    attempt: need(&params, "attemptId")?,
                    pane: need(&params, "paneId")?,
                    outcome: field(&params, "outcome")?.context("invalid_args: missing outcome")?,
                    summary: need(&params, "summary")?,
                };
                Ok(serde_json::to_value(tasks::report(self.store, &report)?)?)
            }
            "message.send" => {
                let chat_id = need(&params, "chatId")?;
                if let Some(pane) = params["paneId"].as_str().filter(|id| !id.is_empty()) {
                    let bot_sender = self.store.tx(|repos, _| {
                        Ok(repos.bots.pane_owner(pane)?.is_some())
                    })?;
                    if bot_sender {
                        anyhow::ensure!(
                            self.store.tx(|repos, _| Ok(repos.chats.snapshot(chat_id)?.is_bot()))?,
                            "invalid_args: from a bot pane, use say to reply or message to ask in another chat"
                        );
                        return self.agent_action(AgentAction::Direct, &params);
                    }
                }
                let message = transcript::SendMessage {
                    chat_id,
                    text: string_field(&params, "text"),
                    paths: crate::domain::strings(&params["attachmentPaths"]),
                    nonce: params["clientNonce"].as_str(),
                    reply_to: params["replyTo"].as_str(),
                    rich_text: params["richText"].as_str(),
                };
                let entry_id = transcript::send(self.store, self.user, self.wake_bot, &message)?;
                Ok(json!({ "entryId": entry_id }))
            }
            "bot.listModels" => match herdr::models(need(&params, "provider")?) {
                Ok(catalog) => Ok(serde_json::to_value(catalog)?),
                Err(error) => Ok(json!({
                    "source": "unavailable", "models": [], "error": format!("{error:#}"),
                })),
            },
            "bot.create" | "bot.quickCreate" => {
                let mut request: create_bot::CreateBotRequest = serde_json::from_value(params)
                    .context("invalid_args: invalid bot creation request")?;
                let _roster = self.sessions.roster.lock().unwrap();
                let bot_id = if method == "bot.quickCreate" {
                    let locale = request.locale.take().unwrap_or_default();
                    bots::quick_create_bot(
                        self.store,
                        &self.sessions.herdr,
                        request.into_input()?,
                        &locale,
                        self.enqueue_greeting,
                    )
                } else {
                    bots::create_bot(self.store, &self.sessions.herdr, request.into_input()?)
                }?;
                self.bot_profile_response(&bot_id)
            }
            "bot.retrySetup" | "bot.updateLaunchSettings" => {
                let _roster = self.sessions.roster.lock().unwrap();
                let bot_id =
                    bots::relaunch_bot(self.store, self.sessions, relaunch_bot::input(&params)?)?;
                self.bot_profile_response(&bot_id)
            }
            "bot.listAdoptable" => {
                let candidates = bots::get_adoption_candidates(self.store, self.sessions)?;
                Ok(serde_json::to_value(candidates)?)
            }
            "bot.focus" => {
                bots::focus_bot(
                    self.store,
                    &self.sessions.herdr,
                    &BotId::from(need(&params, "botId")?),
                )?;
                Ok(Value::Null)
            }
            "bot.connect" => bots::connect_bot(
                self.store,
                self.sessions,
                &BotId::from(need(&params, "botId")?),
            )
            .map(|agent| agent.into_response()),
            "prompt.answer" => {
                use crate::domain::prompt::{AnswerPrompt, PromptAction};
                let action = match need(&params, "action")? {
                    "open" => PromptAction::Open,
                    "option" => PromptAction::Option(need(&params, "key")?),
                    "cancel" => PromptAction::Cancel,
                    "next" => PromptAction::Next,
                    "text" => PromptAction::Text(need(&params, "text")?),
                    _ => bail!("invalid_answer: unsupported action"),
                };
                let request = AnswerPrompt {
                    bot_id: need(&params, "botId")?,
                    signature: need(&params, "signature")?,
                    action,
                };
                let chat = prompts::answer(self.store, self.sessions, self.user, request)?;
                Ok(json!({ "chat": chat }))
            }
            "cli.say" => {
                use crate::application::PostedReply;
                let reply = crate::application::post_reply(
                    self.store,
                    self.sessions,
                    self.user,
                    self.wake_bot,
                    &Self::action_input(&params)?,
                    field(&params, "decision")?.flatten(),
                )?;
                Ok(match reply {
                    PostedReply::Message(action) => action.into(),
                    PostedReply::Review { decision } => json!({ "decision": decision }),
                })
            }
            "cli.pass" => self.agent_action(AgentAction::Pass, &params),
            "cli.message" => self.agent_action(AgentAction::Message, &params),
            "cli.dm" => self.agent_action(AgentAction::Direct, &params),
            "cli.whoami" | "cli.profile" => Ok(json!(chats::profile_for_pane(
                self.store,
                need(&params, "paneId")?
            )?)),
            "cli.profileUpdate" => Ok(json!(profile::update_for_pane(
                self.store,
                need(&params, "paneId")?,
                &params,
            )?)),
            _ => bail!("unknown_method: {method}"),
        }
    }
}
pub fn wire_error(error: &anyhow::Error) -> Value {
    json!(WireError::from(error))
}

#[derive(serde::Serialize, serde::Deserialize)]
struct WireError {
    code: String,
    message: String,
}

impl From<&anyhow::Error> for WireError {
    fn from(error: &anyhow::Error) -> Self {
        let message = format!("{error:#}");
        Self {
            code: error_code(&message).to_owned(),
            message,
        }
    }
}

fn error_code(message: &str) -> &str {
    message
        .split_once(':')
        .map(|(code, _)| code)
        .filter(|code| {
            code.chars()
                .all(|character| character.is_ascii_lowercase() || character == '_')
        })
        .unwrap_or("internal")
}
