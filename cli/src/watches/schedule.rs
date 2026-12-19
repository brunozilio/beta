use super::{Poll, Tally, Trigger, Watch};
use crate::tools::cron::Schedule;
use json::Value;

const MINUTE_MS: i64 = 60_000;

const MISSED_MS: i64 = 2 * MINUTE_MS;

pub fn due(watch: &Watch, tally: &Tally, now_ms: i64, offset_minutes: i64) -> bool {
    let hooked = matches!(watch.trigger, Trigger::Webhook(_));
    if watch.paused || hooked {
        return false;
    }
    if watch.cron.is_empty() {
        return now_ms - tally.last_ms >= watch.every as i64 * MINUTE_MS;
    }
    let Ok(schedule) = Schedule::parse(&watch.cron) else {
        return false;
    };
    let from = tally.last_ms.max(now_ms - MISSED_MS);
    schedule
        .next_after(from, offset_minutes)
        .is_some_and(|next| next <= now_ms)
}

pub fn items(body: &str, poll: &Poll) -> Result<Vec<Value>, String> {
    let service = &poll.service;
    let value =
        json::parse(body).map_err(|_| format!("{service} did not answer JSON at {}", poll.path))?;
    let mut at = &value;
    for step in poll.items.split('.').filter(|step| !step.is_empty()) {
        at = at.get(step).ok_or_else(|| {
            format!(
                "the answer of {service} has no `{}`; fix `items` in the watch",
                poll.items
            )
        })?;
    }
    at.as_array().map(<[Value]>::to_vec).ok_or_else(|| {
        format!(
            "`{}` in the answer of {service} is not a list; fix `items` in the watch",
            poll.items
        )
    })
}

fn key(item: &Value, poll: &Poll) -> String {
    match item.get(&poll.key) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_json(),
        None => item.to_json(),
    }
}

pub fn title(item: &Value, poll: &Poll) -> String {
    let named = item.get(&poll.title).and_then(Value::as_str);
    named.map_or_else(|| key(item, poll), str::to_string)
}

pub fn headline(event: &Value) -> String {
    let data = event.get("data").unwrap_or(&Value::Null);
    let named = ["title", "subject", "name", "summary"]
        .iter()
        .find_map(|key| data.get(key).and_then(Value::as_str));
    let id = event.get("eventId").and_then(Value::as_str).unwrap_or("");
    let kind = event.get("name").and_then(Value::as_str).unwrap_or("event");
    format!("{kind}: {}", named.unwrap_or(id))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fresh {
    pub new: Vec<Value>,
    pub seen: Vec<String>,
}

pub fn fresh(items: &[Value], poll: &Poll, seen: &[String], most: usize) -> Fresh {
    let current: Vec<String> = items.iter().map(|item| key(item, poll)).collect();
    let mut kept: Vec<String> = seen
        .iter()
        .filter(|key| current.contains(key))
        .cloned()
        .collect();
    let mut new = Vec::new();
    for (item, key) in items.iter().zip(current) {
        if new.len() == most {
            break;
        }
        if !kept.contains(&key) {
            kept.push(key);
            new.push(item.clone());
        }
    }
    Fresh { new, seen: kept }
}

#[cfg(test)]
mod tests;
