use super::ORIGIN;
use super::decode::Fold;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::wires::Step;
use crate::ai_providers::wires::common::{call_input, cut, put, say, seal};
use json::Value;
use sdk::{Block, Event, Usage};

fn message_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) {
    let text: String = item
        .list("content")
        .iter()
        .map(|part| match part.text("type") {
            "output_text" => part.text("text"),
            "refusal" => part.text("refusal"),
            _ => "",
        })
        .collect();
    if !text.is_empty() && !fold.text_since {
        say(out, &text);
        fold.said = true;
    }
    if !text.is_empty() {
        cut(out);
    }
    fold.text_since = false;
}

fn reasoning_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) {
    let summary: Vec<&str> = item
        .list("summary")
        .iter()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect();
    let encrypted = item
        .get("encrypted_content")
        .and_then(Value::as_str)
        .map(str::to_string);
    if fold.thought_since {
        seal(out, encrypted, Some(ORIGIN));
        cut(out);
    } else {
        put(
            out,
            Block::Thinking {
                text: summary.join("\n\n"),
                payload: encrypted,
                origin: Some(ORIGIN.to_string()),
            },
        );
    }
    fold.thought_since = false;
    fold.thought = false;
    fold.any = true;
}

fn search_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) {
    let id = item.text("id").to_string();
    let action = item.at("action");
    let query = action
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_else(|| action.text("url"));
    out.push(Event::Searching {
        id: id.clone(),
        query: query.to_string(),
    });
    out.push(Event::Searched {
        id,
        found: item.text("status").to_string(),
    });
    fold.searches += 1;
    out.push(Event::Usage(Usage {
        searches: Some(fold.searches),
        ..Usage::default()
    }));
    put(
        out,
        Block::Native {
            origin: ORIGIN.to_string(),
            item: item.clone(),
        },
    );
    fold.any = true;
}

fn call_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) -> Step {
    let name = item.text("name").to_string();
    let input = match call_input(&name, item.text("arguments")) {
        Ok(input) => input,
        Err(_) if item.text("status") == "incomplete" => {
            fold.any = true;
            return Ok(());
        }
        Err(broken) => return Err(broken),
    };
    let id = match item.text("call_id") {
        "" => item.text("id"),
        call => call,
    };
    put(
        out,
        Block::ToolUse {
            id: id.to_string(),
            name,
            input,
        },
    );
    fold.called = true;
    fold.any = true;
    Ok(())
}

pub(super) fn output_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) -> Step {
    if !item.is_object() {
        return Ok(());
    }
    let id = match item.text("id") {
        "" => item.to_json(),
        known => known.to_string(),
    };
    if fold.seen.contains(&id) {
        return Ok(());
    }
    fold.seen.push(id);
    match item.text("type") {
        "message" => message_item(fold, item, out),
        "reasoning" => reasoning_item(fold, item, out),
        "web_search_call" => search_item(fold, item, out),
        "function_call" => call_item(fold, item, out)?,
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
