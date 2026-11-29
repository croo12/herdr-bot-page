use super::Controller;
use crate::{
    domain::{need, now},
    storage::{Automation, AutomationRun},
};
use anyhow::{Context, Result};
use serde_json::{json, Value};

impl From<Automation> for Value {
    fn from(item: Automation) -> Self {
        json!({"id":item.id,"chatId":item.chat,"botId":item.bot,"prompt":item.prompt,"nextAt":item.next_at,"intervalMinutes":item.interval_minutes,"paused":item.paused})
    }
}
impl From<AutomationRun> for Value {
    fn from(run: AutomationRun) -> Self {
        json!({"started":run.started,"entryId":run.entry,"error":run.error})
    }
}

impl Controller<'_> {
    pub(super) fn automation(&self, method: &str, params: &Value) -> Result<Value> {
        let at = now() as i64;
        self.store.tx(|repos, events| match method {
            "automation.create" => {
                let interval = super::field::<Option<i64>>(params, "intervalMinutes")?.flatten();
                let id = repos.create_automation(
                    need(params, "chatId")?,
                    need(params, "botId")?,
                    need(params, "prompt")?,
                    params["firstAt"]
                        .as_i64()
                        .context("invalid_args: expected firstAt")?,
                    interval,
                    at,
                )?;
                Ok(id.into())
            }
            "automation.list" => Ok(Value::Array(
                repos
                    .automations
                    .list(need(params, "chatId")?)?
                    .into_iter()
                    .map(Value::from)
                    .collect(),
            )),
            "automation.history" => Ok(Value::Array(
                repos
                    .automations
                    .history(need(params, "id")?)?
                    .into_iter()
                    .map(Value::from)
                    .collect(),
            )),
            "automation.pause" => {
                repos.automations.pause(
                    need(params, "id")?,
                    params["paused"]
                        .as_bool()
                        .context("invalid_args: expected paused")?,
                )?;
                Ok(Value::Null)
            }
            "automation.run" => {
                repos.dispatch_automation(need(params, "id")?, at, true, self.user, events)?;
                Ok(Value::Null)
            }
            "automation.delete" => {
                repos.automations.delete(need(params, "id")?)?;
                Ok(Value::Null)
            }
            _ => anyhow::bail!("unknown_method: {method}"),
        })
    }
}
