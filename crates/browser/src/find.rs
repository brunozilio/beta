use json::Value;

use crate::asked;
use crate::session::Ask;
use crate::value::{is_true, list, text, text_result};

pub const MOST: usize = 20;

const STOP_WORDS: [&str; 22] = [
    "the",
    "a",
    "an",
    "of",
    "on",
    "in",
    "to",
    "for",
    "with",
    "and",
    "or",
    "that",
    "this",
    "is",
    "at",
    "by",
    "from",
    "element",
    "elements",
    "containing",
    "contains",
    "named",
];

const ROLE_WORDS: [(&str, &[&str]); 21] = [
    ("button", &["button"]),
    ("btn", &["button"]),
    ("link", &["link"]),
    ("links", &["link"]),
    (
        "input",
        &[
            "textbox",
            "searchbox",
            "combobox",
            "spinbutton",
            "checkbox",
            "radio",
            "slider",
        ],
    ),
    ("field", &["textbox", "searchbox", "combobox", "spinbutton"]),
    ("box", &["textbox", "searchbox", "combobox", "checkbox"]),
    ("textbox", &["textbox", "searchbox"]),
    ("textarea", &["textbox"]),
    (
        "bar",
        &[
            "searchbox",
            "textbox",
            "combobox",
            "navigation",
            "toolbar",
            "menubar",
            "tablist",
        ],
    ),
    ("checkbox", &["checkbox"]),
    ("radio", &["radio"]),
    ("dropdown", &["combobox", "listbox", "button"]),
    ("select", &["combobox", "listbox"]),
    ("tab", &["tab"]),
    ("menu", &["menu", "menubar", "menuitem", "button"]),
    ("image", &["img", "image"]),
    ("icon", &["img", "image", "button"]),
    ("heading", &["heading"]),
    ("title", &["heading"]),
    ("upload", &["file"]),
];

struct Scored<'a> {
    score: f64,
    candidate: &'a Value,
}

struct Query<'a> {
    phrase: &'a str,
    terms: Vec<&'a str>,
    role_words: Vec<&'a str>,
    roles: Vec<&'static str>,
}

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

fn rank<'a>(query: &str, candidates: &'a [Value]) -> Vec<Scored<'a>> {
    let lowered = query.to_lowercase();
    let words = words(&lowered);
    let (role_words, terms): (Vec<&str>, Vec<&str>) = words
        .iter()
        .map(String::as_str)
        .partition(|word| ROLE_WORDS.iter().any(|(role_word, _)| role_word == word));
    let roles = role_words
        .iter()
        .flat_map(|word| {
            ROLE_WORDS
                .iter()
                .filter(move |(role_word, _)| role_word == word)
        })
        .flat_map(|(_, roles)| roles.iter().copied())
        .collect();
    let query = Query {
        phrase: &lowered,
        terms,
        role_words,
        roles,
    };
    let mut scored: Vec<Scored<'a>> = candidates
        .iter()
        .map(|candidate| Scored {
            score: score(candidate, &query),
            candidate,
        })
        .filter(|scored| scored.score > 0.0)
        .collect();
    scored.sort_by(|a, b| b.score.total_cmp(&a.score));
    let best = scored.first().map_or(0.0, |scored| scored.score);
    let floor = (best * 0.45).max(1.0);
    scored.retain(|scored| scored.score >= floor);
    scored
}

fn score(candidate: &Value, query: &Query) -> f64 {
    let field = |name: &str| text(candidate, name).to_lowercase();
    let (name, body, role) = (field("name"), field("text"), field("role"));
    let attributes = attributes(candidate).to_lowercase();
    let mut total = 0.0;
    let mut matched = 0;
    for term in &query.terms {
        let gained = term_score(term, &name, &body, &attributes);
        if gained > 0.0 {
            matched += 1;
        }
        total += gained;
    }
    if !query.terms.is_empty() && matched == 0 {
        return role_only(query, &role, &name, &attributes);
    }
    if !query.terms.is_empty() {
        total *= f64::from(matched) / query.terms.len() as f64;
    }
    let phrase_terms = query.terms.join(" ");
    if phrase_terms.len() > 2 && (name.contains(&phrase_terms) || body.contains(&phrase_terms)) {
        total += 3.0;
    }
    if !query.phrase.is_empty() && name == query.phrase {
        total += 3.0;
    }
    total += role_bonus(&query.roles, &role, &name, &attributes);
    if is_true(candidate, "interactive") {
        total += 0.4;
    }
    if is_true(candidate, "visible") {
        total += 0.3;
    }
    total
}

fn role_only(query: &Query, role: &str, name: &str, attributes: &str) -> f64 {
    if query.role_words.is_empty() || query.terms.iter().any(|term| term.len() > 3) {
        return 0.0;
    }
    role_bonus(&query.roles, role, name, attributes)
}

fn role_bonus(roles: &[&str], role: &str, name: &str, attributes: &str) -> f64 {
    if roles.is_empty() {
        return 0.0;
    }
    if roles.contains(&role) || (roles.contains(&"file") && attributes.contains("type=file")) {
        return 2.5;
    }
    let search = name.contains("search") || attributes.contains("search");
    if roles.contains(&"searchbox") && search && role == "textbox" {
        return 2.0;
    }
    0.0
}

fn term_score(term: &str, name: &str, body: &str, attributes: &str) -> f64 {
    if has_word(name, term) {
        3.0
    } else if name.contains(term) {
        2.0
    } else if has_word(body, term) {
        1.6
    } else if has_word(attributes, term) || attributes.contains(term) {
        1.2
    } else if body.contains(term) {
        1.0
    } else if term.len() >= 5 && (near(name, term) || near(attributes, term)) {
        0.8
    } else {
        0.0
    }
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

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && !STOP_WORDS.contains(word))
        .map(str::to_string)
        .collect()
}

fn has_word(haystack: &str, word: &str) -> bool {
    haystack.split(|c: char| !c.is_alphanumeric()).any(|part| {
        part == word || part.strip_suffix('s') == Some(word) || word.strip_suffix('s') == Some(part)
    })
}

fn near(haystack: &str, term: &str) -> bool {
    let cut = term
        .char_indices()
        .nth(term.chars().count() * 3 / 4)
        .map_or(term.len(), |(at, _)| at);
    let stem = &term[..cut];
    haystack
        .split(|c: char| !c.is_alphanumeric())
        .any(|part| part.len() >= 4 && (part.starts_with(stem) || term.starts_with(part)))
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
