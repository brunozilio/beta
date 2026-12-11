use super::{Poll, Tally, Trigger, Watch};
use json::Value;

const MINUTE_MS: i64 = 60_000;

pub fn due(watch: &Watch, tally: &Tally, now_ms: i64) -> bool {
    let hooked = matches!(watch.trigger, Trigger::Webhook(_));
    !watch.paused && !hooked && now_ms - tally.last_ms >= watch.every as i64 * MINUTE_MS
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
mod tests {
    use super::*;
    use crate::watches::tests::polling;

    fn poll() -> Poll {
        match polling().trigger {
            Trigger::Poll(poll) => poll,
            Trigger::Clock | Trigger::Event(_) | Trigger::Webhook(_) => unreachable!(),
        }
    }

    fn answer() -> Vec<Value> {
        let body = r#"{"monitors":[{"id":1,"name":"API errors"},{"id":2,"name":"Latency"}]}"#;
        items(body, &poll()).unwrap()
    }

    #[test]
    fn a_watch_is_due_once_its_minutes_have_passed_and_never_while_paused() {
        let watch = polling();
        let tally = Tally {
            last_ms: 1_000,
            ..Tally::default()
        };
        assert!(!due(&watch, &tally, 1_000 + 14 * MINUTE_MS));
        assert!(due(&watch, &tally, 1_000 + 15 * MINUTE_MS));
        let paused = Watch {
            paused: true,
            ..watch
        };
        assert!(!due(&paused, &tally, i64::MAX));
    }

    #[test]
    fn items_are_found_by_a_dotted_path_and_a_wrong_one_says_so() {
        assert_eq!(answer().len(), 2);
        assert_eq!(title(&answer()[0], &poll()), "API errors");
        let nested = Poll {
            items: "data.list".to_string(),
            ..poll()
        };
        assert_eq!(items(r#"{"data":{"list":[]}}"#, &nested), Ok(Vec::new()));
        assert!(
            items("[]", &poll())
                .unwrap_err()
                .contains("has no `monitors`")
        );
        assert!(
            items("<html>", &poll())
                .unwrap_err()
                .contains("did not answer JSON")
        );
        let flat = Poll {
            items: String::new(),
            ..poll()
        };
        assert_eq!(items("[1]", &flat).unwrap().len(), 1);
    }

    #[test]
    fn only_items_not_seen_start_runs_and_one_that_clears_can_start_again() {
        let first = fresh(&answer(), &poll(), &[], 5);
        assert_eq!(first.new.len(), 2);
        let again = fresh(&answer(), &poll(), &first.seen, 5);
        assert!(again.new.is_empty());
        let cleared = fresh(&answer()[1..], &poll(), &again.seen, 5);
        assert_eq!(cleared.seen, vec!["2".to_string()]);
        let back = fresh(&answer(), &poll(), &cleared.seen, 5);
        assert_eq!(back.new, vec![answer()[0].clone()]);
    }

    #[test]
    fn a_burst_starts_at_most_the_limit_and_leaves_the_rest_for_the_next_check() {
        let first = fresh(&answer(), &poll(), &[], 1);
        assert_eq!((first.new.len(), first.seen.len()), (1, 1));
        let next = fresh(&answer(), &poll(), &first.seen, 1);
        assert_eq!(next.new, vec![answer()[1].clone()]);
    }
}
