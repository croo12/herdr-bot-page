use crate::{
    domain::{bot::BotId, ChatJob, Turn},
    infrastructure::AgentSessions,
    modules::{bots, turns},
    storage::Store,
};
use anyhow::{anyhow, Result};

pub(crate) fn run_chat(
    store: &Store,
    sessions: &AgentSessions,
    target: &str,
    job: &ChatJob,
) -> Result<()> {
    let (bot, pane) = {
        let _roster = sessions.roster.lock().unwrap();
        let chat = store.tx(|repos, _| repos.chats.snapshot(target))?;
        let bot = match &job.delivery {
            Some(delivery) if chat.has_bot(&delivery.bot) => delivery.bot.clone(),
            Some(_) => return Ok(()),
            // The only unsolicited turn is the introduction in a newly created user DM.
            None => chat
                .bot_ids()
                .next()
                .ok_or_else(|| anyhow!("unknown_bot: empty direct chat"))?
                .to_owned(),
        };
        if chat.archived()
            || sessions.active.lock().unwrap().contains_key(&bot)
            || store.tx(|repos, _| repos.reviews.pending_for(&bot))?
        {
            return Ok(());
        }
        let live = bots::connect_for_turn(store, &sessions.herdr, &BotId::from(bot.as_str()))?;
        if matches!(live.status(), Some("working" | "blocked")) {
            return Ok(());
        }
        let pane = live.required_pane()?.to_owned();
        let started = store.tx(|repos, _| {
            if let Some(delivery) = &job.delivery {
                if !repos.inbox.start(delivery)? {
                    return Ok(false);
                }
            }
            // Herdr can keep running this request after the engine loses its wait response.
            repos
                .prompts
                .record_peer_turn(&bot, &pane, &job.context, target)?;
            Ok(true)
        })?;
        if !started {
            return Ok(());
        }
        let mut turn = Turn::new(target, &job.seed, job.depth, job.context.clone());
        turn.delivery = job.delivery.clone();
        sessions.active.lock().unwrap().insert(bot.clone(), turn);
        (bot, pane)
    };
    let result = turns::run_chat_turn(
        store,
        sessions,
        &bot,
        &pane,
        target,
        &job.seed,
        &job.context,
    );
    let _roster = sessions.roster.lock().unwrap();
    let turn = sessions.active.lock().unwrap().remove(&bot);
    result?;
    store.tx(|repos, _| repos.prompts.clear_peer_turn(&bot))?;
    if let Some(turn) = turn {
        if !turn.passed && turn.spoken == 0 {
            store.notice(target, &format!("{bot} finished without posting a reply."));
        }
    }
    Ok(())
}
