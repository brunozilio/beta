use crate::value::{cut, list, object, said, text};
use json::Value;

pub fn said_back(dialog: &Value, value: Option<&Value>) -> String {
    let choices = match list(dialog, "choices") {
        [] => list(dialog, "levels"),
        choices => choices,
    };
    let chosen = |at: Option<&Value>| {
        let at = at.and_then(Value::as_f64)?;
        let at = (at >= 0.0 && at.fract() == 0.0).then_some(at as usize)?;
        choices.get(at).map(|choice| said(Some(choice)))
    };
    let index = value.and_then(|value| value.get("index"));
    if let Some(found) = chosen(value).or_else(|| chosen(index)) {
        return found;
    }
    match text(dialog, "kind") {
        "secret" => return "Sent".to_string(),
        "signing" => return "Done".to_string(),
        _ => {}
    }
    match value {
        Some(Value::String(words)) if words.chars().count() > 80 => {
            format!("{}…", cut(words, 80))
        }
        Some(Value::String(words)) => words.clone(),
        _ => "Done".to_string(),
    }
}

pub fn message(fields: Vec<(&str, Value)>) -> String {
    format!("{}\n", object(fields).to_json())
}

#[cfg(test)]
mod tests;
