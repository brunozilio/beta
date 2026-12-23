use crate::value::{list, set, string, text};
use json::Value;

pub const FIELD: &str = "glimpse";
const LINE: usize = 400;
const AIMS: [&str; 4] = ["description", "file_path", "pattern", "command"];

fn picked(item: &Value, names: &[&str]) -> Value {
    let named = ["id", "kind", "at"].iter().chain(names);
    let fields = named.filter_map(|name| Some((name.to_string(), item.get(name)?.clone())));
    Value::Object(fields.collect())
}

fn lined(item: &Value) -> Value {
    let mut short = picked(item, &[]);
    let line = text(item, "text").lines().next().unwrap_or_default();
    set(&mut short, "text", string(crate::value::cut(line, LINE)));
    short
}

fn aimed(item: &Value) -> Value {
    let mut short = picked(item, &["name", "status"]);
    let input = item.get("input").unwrap_or(&Value::Null);
    let aims = AIMS.iter().filter_map(|name| {
        let aim = input.get(name)?.as_str()?;
        Some((name.to_string(), string(crate::value::cut(aim, LINE))))
    });
    set(&mut short, "input", Value::Object(aims.collect()));
    short
}

struct Ends {
    error: Option<usize>,
    result: Option<usize>,
    plan: Option<usize>,
    live: Option<usize>,
    drawing: String,
    pending: bool,
}

impl Ends {
    fn of(card: &Value) -> Ends {
        let items = list(card, "items");
        let last = |kinds: &[&str]| {
            items
                .iter()
                .rposition(|item| kinds.contains(&text(item, "kind")))
        };
        let asks = |item: &&Value| text(item, "status") == "pending" && !drawing(item).is_empty();
        Ends {
            error: last(&["error"]),
            result: last(&["result"]),
            plan: last(&["plan"]),
            live: last(&["tool", "text", "agent"]).filter(|_| text(card, "state") == "running"),
            drawing: items.iter().rfind(asks).map_or("", drawing).to_string(),
            pending: text(card, "planState") == "pending",
        }
    }

    fn keep(&self, at: usize, item: &Value) -> Option<Value> {
        let here = Some(at);
        let waits = text(item, "status") == "pending";
        if !self.drawing.is_empty() && text(item, "id") == self.drawing {
            return Some(item.clone());
        }
        match text(item, "kind") {
            "ask" | "dialog" if waits => Some(item.clone()),
            "ask" => Some(picked(item, &["ask", "status"])),
            "pull" => Some(item.clone()),
            "user" => Some(picked(item, &["images"])),
            "verdict" => Some(picked(item, &["approved"])),
            "note" if text(item, "about") == "restart" => Some(picked(item, &["about"])),
            "error" if here == self.error => Some(item.clone()),
            "plan" if here == self.plan && self.pending => Some(item.clone()),
            "plan" if here == self.plan => Some(picked(item, &[])),
            "result" if here == self.result => Some(lined(item)),
            "text" if here == self.live => Some(lined(item)),
            "tool" if here == self.live => Some(aimed(item)),
            "agent" if here == self.live => Some(picked(item, &["label", "status"])),
            _ => None,
        }
    }
}

fn drawing(item: &Value) -> &str {
    text(item, "drawing")
}

pub fn glimpse(card: &Value) -> Value {
    let Value::Object(fields) = card else {
        return card.clone();
    };
    let ends = Ends::of(card);
    let each = |(name, value): &(String, Value)| {
        let shown = match name.as_str() {
            "items" => {
                let items = list(card, "items").iter().enumerate();
                Value::Array(items.filter_map(|(at, item)| ends.keep(at, item)).collect())
            }
            "threads" => Value::Array(Vec::new()),
            "description" => string(""),
            "plan" if !ends.pending => string(""),
            _ => value.clone(),
        };
        (name.clone(), shown)
    };
    let mut shown = Value::Object(fields.iter().map(each).collect());
    set(&mut shown, FIELD, Value::Bool(true));
    shown
}

#[cfg(test)]
mod tests;
