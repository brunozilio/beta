use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use json::Value;

use super::knock;
use super::wire::{browsers_of, resolved_of};
use crate::hub::{BrowserInfo, Hub, Resolved};
use crate::value::{number, object, string};

#[derive(Clone)]
pub enum Link {
    Local(Hub),
    Remote { port: u16, key: Arc<Vec<u8>> },
}

fn unanswered(reply: Value) -> Result<Value, String> {
    if let Some(error) = reply.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    Ok(reply.get("ok").cloned().unwrap_or(Value::Null))
}

impl Link {
    pub fn browsers(&self, cancel: &AtomicBool) -> Result<Vec<BrowserInfo>, String> {
        match self {
            Link::Local(hub) => Ok(hub.browsers()),
            Link::Remote { .. } => Ok(browsers_of(&self.remote("browsers", vec![], cancel)?)),
        }
    }

    pub fn resolve(&self, session: &str, cancel: &AtomicBool) -> Result<Resolved, String> {
        match self {
            Link::Local(hub) => Ok(hub.resolve(session)),
            Link::Remote { .. } => {
                let fields = vec![("session", string(session))];
                Ok(resolved_of(&self.remote("resolve", fields, cancel)?))
            }
        }
    }

    pub fn chosen(&self, session: &str, cancel: &AtomicBool) -> Result<Option<String>, String> {
        match self {
            Link::Local(hub) => Ok(hub.chosen(session)),
            Link::Remote { .. } => {
                let fields = vec![("session", string(session))];
                Ok(self
                    .remote("chosen", fields, cancel)?
                    .as_str()
                    .map(str::to_string))
            }
        }
    }

    pub fn choose(&self, session: &str, device: &str, cancel: &AtomicBool) -> Result<bool, String> {
        match self {
            Link::Local(hub) => Ok(hub.choose(session, device)),
            Link::Remote { .. } => {
                let fields = vec![("session", string(session)), ("device", string(device))];
                Ok(self.remote("choose", fields, cancel)? == Value::Bool(true))
            }
        }
    }

    pub fn pair(
        &self,
        session: &str,
        wait: Duration,
        cancel: &AtomicBool,
    ) -> Result<BrowserInfo, String> {
        match self {
            Link::Local(hub) => hub.pair(session, wait),
            Link::Remote { .. } => {
                let fields = vec![
                    ("session", string(session)),
                    ("wait", number(wait.as_secs() as f64)),
                ];
                let paired = unanswered(self.remote("pair", fields, cancel)?)?;
                BrowserInfo::from_json(&paired).ok_or_else(|| crate::hub::DISCONNECTED.to_string())
            }
        }
    }

    pub fn call(
        &self,
        device: &str,
        message: Value,
        wait: Duration,
        cancel: &AtomicBool,
    ) -> Result<Value, String> {
        match self {
            Link::Local(hub) => hub.call(device, message, wait),
            Link::Remote { .. } => {
                let fields = vec![
                    ("device", string(device)),
                    ("message", message),
                    ("wait", number(wait.as_secs() as f64)),
                ];
                unanswered(self.remote("call", fields, cancel)?)
            }
        }
    }

    pub fn drop_all(&self, cancel: &AtomicBool) -> Result<(), String> {
        match self {
            Link::Local(hub) => {
                hub.drop_all();
                Ok(())
            }
            Link::Remote { .. } => unanswered(self.remote("drop", vec![], cancel)?).map(|_| ()),
        }
    }

    fn remote(
        &self,
        op: &str,
        mut fields: Vec<(&str, Value)>,
        cancel: &AtomicBool,
    ) -> Result<Value, String> {
        let Link::Remote { port, key } = self else {
            return Err("not a remote browser hub".to_string());
        };
        fields.push(("op", string(op)));
        if cancel.load(Ordering::SeqCst) {
            return Err("the call was cancelled".to_string());
        }
        let body = knock::asked(*port, key, &object(fields).to_json()).map_err(|e| {
            format!(
                "cannot reach the {} session that hosts the browser link: {e}. Try again.",
                toolbox::brand::title()
            )
        })?;
        json::parse(&String::from_utf8_lossy(&body))
    }
}

#[cfg(test)]
mod tests;
