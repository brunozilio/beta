use super::Conn;
use super::rpc::{messages, object, string, text};
use json::Value;

const WINDOW_S: u64 = 15;
const LISTEN: &str = "subscriptions/listen";
const ACKNOWLEDGED: &str = "notifications/subscriptions/acknowledged";
const CHANGED: &str = "notifications/tasks";

pub enum Heard {
    Changed(Value),
    Quiet,
    Deaf,
}

fn accepted(message: &Value, id: &str) -> bool {
    let params = message.get("params");
    let agreed = params.and_then(|params| params.get("notifications"));
    let ids = agreed.and_then(|agreed| agreed.get("taskIds"));
    let listed = ids.and_then(Value::as_array).unwrap_or_default();
    listed.iter().any(|each| each.as_str() == Some(id))
}

fn read(seen: &str, id: &str) -> (bool, Option<Value>) {
    let mut acknowledged = false;
    for message in messages(seen) {
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        match text(&message, "method") {
            ACKNOWLEDGED => acknowledged |= accepted(&message, id),
            CHANGED if text(&params, "taskId") == id => return (acknowledged, Some(params)),
            _ => {}
        }
    }
    (acknowledged, None)
}

impl Conn<'_> {
    pub fn listened(&mut self, id: &str, stopped: &dyn Fn() -> bool) -> Heard {
        let wanted = object(vec![("taskIds", Value::Array(vec![string(id)]))]);
        let (_, body, _) = self.numbered(LISTEN, object(vec![("notifications", wanted)]));
        let mut seen = String::new();
        let mut going = |bytes: &[u8]| {
            seen.push_str(&String::from_utf8_lossy(bytes));
            read(&seen, id).1.is_none() && !stopped()
        };
        let window = Some(WINDOW_S);
        let Ok((head, _)) = self.streamed_within(&body, (LISTEN, ""), window, &mut going) else {
            return Heard::Deaf;
        };
        match read(&seen, id) {
            (_, Some(state)) => Heard::Changed(state),
            (true, None) if (200..300).contains(&head.status) => Heard::Quiet,
            _ => Heard::Deaf,
        }
    }
}
