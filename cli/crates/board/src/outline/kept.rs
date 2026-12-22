use super::{outline, outline_of, shown, stepped};
use crate::value::{list, set, text};
use json::Value;

pub(super) fn refreshed(item: &mut Value, edited: bool) {
    let Some(old) = item.get("outline").filter(|old| **old != Value::Null) else {
        return;
    };
    let steps = list(old, "steps").iter().filter_map(Value::as_str);
    let steps: Vec<String> = steps.map(str::to_string).collect();
    let plan = text(item, "plan");
    let new = match edited && shown(&stepped(plan)) != steps {
        true => outline_of(plan, 0, &steps),
        false => outline(plan),
    };
    if new != Value::Null {
        set(item, "outline", new);
    }
}

pub fn reread(items: &mut [Value]) {
    let mut edited = false;
    for item in items.iter_mut().rev() {
        match text(item, "kind") {
            "verdict" => edited = item.get("edited") == Some(&Value::Bool(true)),
            "plan" => {
                refreshed(item, edited);
                edited = false;
            }
            _ => {}
        }
    }
}
