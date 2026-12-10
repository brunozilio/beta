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
mod tests {
    use super::*;
    use crate::value::is_true;
    use crate::value::texts;

    fn page() -> Value {
        json::parse(r#"{ "candidates": [
            { "ref": "ref_1", "role": "link", "name": "Home", "visible": true, "interactive": true, "attrs": { "href": "/" } },
            { "ref": "ref_2", "role": "textbox", "name": "Search products", "visible": true, "interactive": true, "attrs": { "placeholder": "Search products", "type": "search" }, "context": "header" },
            { "ref": "ref_3", "role": "button", "name": "Search", "visible": true, "interactive": true },
            { "ref": "ref_4", "role": "heading", "name": "Organic mango, 1 kg", "visible": true },
            { "ref": "ref_5", "role": "button", "name": "Add to cart", "visible": true, "interactive": true, "context": "Organic mango, 1 kg" },
            { "ref": "ref_6", "role": "button", "name": "Sign in", "visible": true, "interactive": true },
            { "ref": "ref_7", "role": "textbox", "name": "Email", "visible": false, "interactive": true, "attrs": { "type": "email" } },
            { "ref": "ref_8", "role": "button", "name": "Upload", "interactive": true, "attrs": { "type": "file" } }
        ]}"#)
        .unwrap()
    }

    fn first(query: &str) -> String {
        let page = page();
        let ranked = rank(query, list(&page, "candidates"));
        ranked
            .first()
            .map(|scored| text(scored.candidate, "ref").to_string())
            .unwrap_or_default()
    }

    #[test]
    fn purpose_and_text_queries_put_the_right_element_first() {
        assert_eq!(first("search bar"), "ref_2");
        assert_eq!(first("search button"), "ref_3");
        assert_eq!(first("add to cart button"), "ref_5");
        assert_eq!(first("organic mango product"), "ref_4");
        assert_eq!(first("sign in button"), "ref_6");
        assert_eq!(first("email field"), "ref_7");
        assert_eq!(first("file upload"), "ref_8");
    }

    #[test]
    fn nothing_matching_says_so_and_matches_list_refs_roles_and_names() {
        assert!(texts(&answer("checkout wizard", &page(), None)).starts_with("No elements found"));
        let found = texts(&answer("search", &page(), None));
        assert!(found.starts_with("Found "), "{found}");
        assert!(found.contains("- ref_3: button \"Search\""), "{found}");
        assert!(found.contains("placeholder=\"Search products\""), "{found}");
        assert!(is_true(&answer(" ", &page(), None), "isError"));
    }

    #[test]
    fn more_than_twenty_matches_are_cut_with_a_note() {
        let many: Vec<String> = (0..30)
            .map(|n| {
                format!(
                    r#"{{"ref":"ref_{n}","role":"link","name":"Product {n}","interactive":true}}"#
                )
            })
            .collect();
        let page = json::parse(&format!(r#"{{"candidates":[{}]}}"#, many.join(","))).unwrap();
        let found = texts(&answer("product link", &page, None));
        assert!(found.starts_with("Found 20 matching elements"), "{found}");
        assert!(
            found.contains("More than 20 elements match (30 in all)"),
            "{found}"
        );
    }
}
