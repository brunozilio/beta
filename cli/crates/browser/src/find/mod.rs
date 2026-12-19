mod rank;

use json::Value;

use crate::asked;
use crate::session::Ask;
use crate::value::{list, text, text_result};
use rank::rank;

pub const MOST: usize = 20;

pub fn answer(query: &str, found: &Value, ask: Option<&Ask>) -> Value {
    let query = query.trim();
    if query.is_empty() {
        return text_result(
            "Describe what to find, e.g. \"search bar\" or \"add to cart button\".",
            true,
        );
    }
    let candidates = list(found, "candidates");
    let by_score: Vec<&Value> = rank(query, candidates)
        .iter()
        .map(|scored| scored.candidate)
        .collect();
    if let Some(chosen) = ask.and_then(|ask| asked::choose(ask, query, candidates, &by_score)) {
        return listing(query, &chosen.picked, chosen.more.then_some(None));
    }
    let more = (by_score.len() > MOST).then_some(Some(by_score.len()));
    listing(query, &by_score, more)
}

fn listing(query: &str, picked: &[&Value], more: Option<Option<usize>>) -> Value {
    if picked.is_empty() {
        return text_result(
            format!(
                "No elements found matching \"{query}\". find only sees what is on the page now. If the target may be elsewhere, use the site's own search or navigate to it; otherwise read_page or take a screenshot."
            ),
            false,
        );
    }
    let lines: Vec<String> = picked
        .iter()
        .take(MOST)
        .map(|candidate| line(candidate))
        .collect();
    let plural = if lines.len() == 1 { "" } else { "s" };
    let mut found = format!(
        "Found {} matching element{plural}:\n\n{}",
        lines.len(),
        lines.join("\n")
    );
    match more {
        Some(Some(total)) => found.push_str(&format!(
            "\n\nMore than {MOST} elements match ({total} in all); use a more specific query to narrow them down."
        )),
        Some(None) => found.push_str(&format!(
            "\n\nMore than {MOST} elements match; use a more specific query to narrow them down."
        )),
        None => {}
    }
    text_result(found, false)
}

pub fn attributes(candidate: &Value) -> String {
    let fields = candidate
        .get("attrs")
        .and_then(Value::as_object)
        .unwrap_or(&[]);
    fields
        .iter()
        .map(|(key, value)| format!("{key}={}", plain(value)))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn plain(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_json(), str::to_string)
}

fn line(candidate: &Value) -> String {
    let mut line = format!("- {}: {}", text(candidate, "ref"), text(candidate, "role"));
    let name = text(candidate, "name");
    if !name.is_empty() {
        line.push_str(&format!(" \"{}\"", clip(name, 100)));
    }
    let shown = ["type", "placeholder", "href", "value"];
    let fields = candidate
        .get("attrs")
        .and_then(Value::as_object)
        .unwrap_or(&[]);
    for (key, value) in fields
        .iter()
        .filter(|(key, _)| shown.contains(&key.as_str()))
    {
        line.push_str(&format!(" {key}=\"{}\"", clip(&plain(value), 80)));
    }
    if candidate.get("visible") == Some(&Value::Bool(false)) {
        line.push_str(" (off-screen)");
    }
    let context = text(candidate, "context");
    if !context.is_empty() {
        line.push_str(&format!(" — in {context}"));
    }
    line
}

fn clip(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests;
