use super::{
    async_question,
    screen::{move_menu_cursor, parse_screen, select_menu_option},
};
use crate::{
    domain::{
        bot::BotId,
        message::Message,
        participant::Participant,
        prompt::{
            AnswerPrompt, Navigation, PendingPrompt, PermissionReview, PromptAction, PromptAnswer,
            PromptKind,
        },
    },
    infrastructure::{
        herdr::{Herdr, HerdrAgent},
        AgentSessions,
    },
    storage::{ChatSnapshot, EntrySnapshot, MessageMetadata, RegisteredBot, Store},
};
use anyhow::{anyhow, bail, Result};
use std::{thread, time::Duration};
fn read_prompt(herdr: &Herdr, pane: &str, provider: &str) -> Result<PendingPrompt> {
    Ok(parse_screen(
        &herdr.text(
            &[
                "agent",
                "read",
                pane,
                "--source",
                "detection",
                "--lines",
                "240",
            ],
            8,
        )?,
        provider,
    ))
}
fn visible(herdr: &Herdr, pane: &str) -> Result<String> {
    herdr.text(&["agent", "read", pane, "--source", "visible"], 8)
}

fn current_prompt(
    herdr: &Herdr,
    pane: &str,
    provider: &str,
    status: &str,
) -> Result<Option<PendingPrompt>> {
    if provider == "codex" && matches!(status, "working" | "done" | "idle" | "blocked") {
        if let Some(prompt) = async_question::parse(&visible(herdr, pane)?) {
            return Ok(Some(prompt));
        }
    }
    if status == "blocked" {
        Ok(Some(read_prompt(herdr, pane, provider)?))
    } else {
        Ok(None)
    }
}

pub(crate) fn refresh_status(
    store: &Store,
    sessions: &AgentSessions,
    bots: &[RegisteredBot],
    agents: &[HerdrAgent],
) -> Result<()> {
    for RegisteredBot { bot, session } in bots {
        let id = bot.id.as_str();
        let live = agents.iter().find(|agent| {
            agent.name() == Some(id)
                && agent.pane_id().is_some()
                && agent.pane_id() == session.pane_id.as_deref()
        });
        let status = live.and_then(HerdrAgent::status).unwrap_or("offline");
        let prompt = if live.is_some() {
            let Ok(prompt) = current_prompt(
                &sessions.herdr,
                session.required_pane()?,
                bot.provider.name(),
                status,
            ) else {
                // An unreadable screen is not evidence that the previous prompt was answered.
                continue;
            };
            prompt
        } else {
            None
        };
        let active_turn = sessions
            .active
            .lock()
            .unwrap()
            .get(id)
            .map(|turn| (turn.chat.clone(), turn.context.clone()));
        let reveal_for_reviewer = store.tx(|repos, events| {
            let turn = match active_turn {
                None if prompt.is_some() => {
                    repos.prompts.peer_turn(id, session.required_pane()?)?
                }
                None if matches!(status, "done" | "idle") => {
                    repos.prompts.clear_peer_turn(id)?;
                    None
                }
                current => current,
            };
            let active_chat = turn
                .as_ref()
                .map(|(chat, context)| context.request_chat(chat));
            let context = turn.as_ref().map(|(_, context)| context);
            // Two consecutive requests can display an identical terminal menu between polls.
            let new_request =
                match (
                    context
                        .filter(|ctx| ctx.requester.is_some())
                        .and_then(|ctx| ctx.request_message()),
                    active_chat,
                    &prompt,
                ) {
                    (Some(message), Some(chat), Some(current)) => !repos
                        .prompts
                        .observed_for_message(id, chat, message, &current.signature)?,
                    _ => false,
                };
            if !new_request
                && session.status.as_deref() == Some(status)
                && session.pending_prompt == prompt
            {
                return Ok(prompt
                    .as_ref()
                    .is_some_and(|form| form.navigation == Some(Navigation::QuestionQueue))
                    && repos
                        .prompts
                        .pending(id)?
                        .is_some_and(|(_, entry)| entry.requested_reviewer().is_some()));
            }
            let pending = repos.prompts.pending(id)?;
            // Herdr can display an already answered menu for one more refresh.
            if !new_request && pending.is_none() {
                if let (Some(current), Some(previous)) = (&prompt, &session.pending_prompt) {
                    if current.signature == previous.signature {
                        return Ok(false);
                    }
                }
            }
            let addressed = match context {
                Some(context) => context.requester.as_deref().zip(context.request_message()),
                None => pending
                    .as_ref()
                    .and_then(|(_, entry)| entry.requested_reviewer().zip(entry.request_message())),
            }
            .map(|(sender, message)| (sender.to_owned(), message.to_owned()));
            let origin = active_chat.map(str::to_owned).or_else(|| {
                pending
                    .as_ref()
                    .map(|(chat, entry)| entry.origin_chat_id().unwrap_or(chat).to_owned())
            });
            let mut same_prompt = false;
            if let Some((previous_chat, mut entry)) = pending {
                if let Some(current) = prompt.as_ref().filter(|current| {
                    (!new_request && entry.matches_prompt(current))
                        || (entry.opens_as(current)
                            && entry.request_message()
                                == addressed.as_ref().map(|(_, message)| message.as_str()))
                }) {
                    entry.set_prompt(current);
                    same_prompt = true;
                } else {
                    entry.resolve_prompt();
                }
                repos.update(&previous_chat, &entry, events)?;
            }
            if let Some(prompt) = prompt.as_ref().filter(|_| !same_prompt) {
                let target = match (&addressed, origin.as_deref()) {
                    (Some((sender, _)), _) => repos
                        .chats
                        .open_direct_snapshot(id, Some(sender), events)?
                        .id()?
                        .to_owned(),
                    (_, Some(chat))
                        if repos.chats.snapshot(chat)?.visible_to(&Participant::User) =>
                    {
                        chat.to_owned()
                    }
                    _ => repos.chats.open_user_direct_id(&bot.id, events)?,
                };
                let mut entry =
                    EntrySnapshot::pending_prompt(id, &bot.name, prompt, origin.as_deref());
                if let Some((sender, question)) = &addressed {
                    entry.address_prompt(sender, question, origin.as_deref() == Some(&target));
                }
                repos.append(&target, entry, events)?;
            }
            repos.update_bot_status(&bot.id, status, prompt.as_ref(), events)?;
            Ok(addressed.is_some()
                && prompt
                    .as_ref()
                    .is_some_and(|form| form.navigation == Some(Navigation::QuestionQueue)))
        })?;
        if reveal_for_reviewer {
            let pane = session.required_pane()?;
            let live = sessions.herdr.get_agent(pane)?;
            if live.name() == Some(id)
                && live.pane_id() == Some(pane)
                && async_question::parse(&visible(&sessions.herdr, pane)?) == prompt
            {
                sessions.herdr.send_key(pane, "shift+left")?;
            }
        }
    }
    Ok(())
}
pub(crate) fn answer(
    store: &Store,
    sessions: &AgentSessions,
    user: &str,
    request: AnswerPrompt<'_>,
) -> Result<ChatSnapshot> {
    let _guard = sessions.roster.lock().unwrap();
    answer_locked(store, sessions, user, request, None)
}

pub(crate) fn answer_locked(
    store: &Store,
    sessions: &AgentSessions,
    user: &str,
    request: AnswerPrompt<'_>,
    review: Option<&PermissionReview>,
) -> Result<ChatSnapshot> {
    let id = request.bot_id;
    let registered = store.tx(|repos, _| repos.bots.registration(&BotId::from(id)))?;
    let pane = registered.session.required_pane()?;
    let live = sessions.herdr.get_agent(pane)?;
    if live.name() != Some(id) || live.pane_id() != Some(pane) {
        bail!("not_blocked: agent is no longer waiting")
    }
    let provider = registered.bot.provider.name();
    let prompt = current_prompt(
        &sessions.herdr,
        pane,
        provider,
        live.status().unwrap_or_default(),
    )?
    .ok_or_else(|| anyhow!("not_blocked: no visible question"))?;
    if request.signature != prompt.signature {
        bail!("prompt_changed: form changed")
    }
    let (_, pending) = store
        .tx(|repos, _| repos.prompts.matching(id, request.signature))?
        .ok_or_else(|| anyhow!("prompt_changed: request already answered"))?;
    if let Some(sender) = pending.requested_reviewer() {
        anyhow::ensure!(
            review.is_some_and(|audit| audit.reviewer_id == sender),
            "invalid_answer: this prompt is addressed to the requesting bot"
        );
    }

    let answer = apply_action(&sessions.herdr, pane, provider, &prompt, request.action)?;
    let completed = answer.as_ref().filter(|_| !prompt.multi_select);
    let (profile, answered_chat) = store.tx(|repos, events| {
        let mut answered_chat = None;
        if let Some(answer) = completed {
            if let Some((target, mut entry)) = repos.prompts.matching(id, request.signature)? {
                if let Some(review) = review {
                    entry.set_review(review);
                } else {
                    entry.clear_pending_review();
                }
                entry.answer_prompt(answer);
                repos.update(&target, &entry, events)?;
                if let Some(review) = review {
                    repos.append_review_reply(&target, entry.id()?, review, events)?;
                } else {
                    let message = Message::new(
                        target.as_str().into(),
                        Participant::User,
                        answer.reply_text(),
                    );
                    let metadata = MessageMetadata {
                        reply_to: Some(entry.id()?),
                        ..Default::default()
                    };
                    repos.append_message(&message, user, &metadata, events)?;
                }
                answered_chat = Some(entry.origin_chat_id().unwrap_or(&target).to_owned());
            }
        }
        Ok((repos.chats.snapshot(id)?, answered_chat))
    })?;
    if prompt.kind == PromptKind::Permission
        && completed.is_some_and(PromptAnswer::declines_permission)
    {
        if let Some(chat) = answered_chat {
            let mut active = sessions.active.lock().unwrap();
            if let Some(turn) = active
                .get_mut(id)
                .filter(|turn| turn.context.request_chat(&turn.chat) == chat)
            {
                let reason = review.map_or("The user declined the request.", |review| {
                    review.reason.as_str()
                });
                turn.denial_reason = Some(reason.to_owned());
            }
        }
    }
    Ok(profile)
}

fn apply_action<'a>(
    herdr: &Herdr,
    pane: &str,
    provider: &str,
    prompt: &'a PendingPrompt,
    action: PromptAction<'_>,
) -> Result<Option<PromptAnswer<'a>>> {
    let press = |key: &str| herdr.send_key(pane, key);
    if prompt.navigation == Some(Navigation::QuestionQueue) {
        if !matches!(action, PromptAction::Open) {
            bail!("invalid_answer: open the pending question first");
        }
        press("shift+left")?;
        return Ok(None);
    }
    let is_async = prompt.navigation == Some(Navigation::AsyncQuestion);
    let read = || {
        if is_async {
            async_question::parse(&visible(herdr, pane)?)
                .ok_or_else(|| anyhow!("prompt_changed: question changed"))
        } else {
            read_prompt(herdr, pane, provider)
        }
    };
    match action {
        PromptAction::Open => bail!("prompt_changed: question is already open"),
        PromptAction::Option(key) => {
            let option = prompt
                .options
                .iter()
                .find(|option| option.key == key)
                .ok_or_else(|| anyhow!("invalid_answer: unknown option"))?;
            if is_async && prompt.free_text_key.as_deref() == Some(key) {
                bail!("invalid_answer: enter an answer");
            }
            if is_async || prompt.navigation == Some(Navigation::Cursor) {
                select_menu_option(prompt, key, read, press)?;
            } else {
                press(key)?;
            }
            Ok(Some(PromptAnswer::Option(option)))
        }
        PromptAction::Cancel if is_async => {
            press("ctrl+]")?;
            Ok(Some(PromptAnswer::Skipped))
        }
        PromptAction::Cancel => {
            press("esc")?;
            Ok(Some(PromptAnswer::Cancelled))
        }
        PromptAction::Next if prompt.multi_select => {
            press("tab")?;
            Ok(None)
        }
        PromptAction::Text(input) => {
            let key = prompt
                .free_text_key
                .as_deref()
                .ok_or_else(|| anyhow!("invalid_answer: unsupported action"))?;
            let text = input.lines().collect::<Vec<_>>().join(" ");
            if is_async {
                anyhow::ensure!(!text.trim().is_empty(), "invalid_answer: enter an answer");
                if key != "text" {
                    move_menu_cursor(prompt, key, read, press)?;
                }
            } else if prompt.navigation != Some(Navigation::Text) {
                press(key)?;
                thread::sleep(Duration::from_millis(500));
            }
            herdr.send_text(pane, &text)?;
            thread::sleep(Duration::from_millis(500));
            if is_async && !async_question::draft_matches(&visible(herdr, pane)?, prompt, &text) {
                bail!("invalid_answer: could not verify the pasted answer in the question; check the terminal");
            }
            press("enter")?;
            Ok(Some(PromptAnswer::Text(text)))
        }
        PromptAction::Next => bail!("invalid_answer: unsupported action"),
    }
}
