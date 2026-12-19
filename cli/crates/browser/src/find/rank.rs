use json::Value;

use super::attributes;
use crate::value::{is_true, text};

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

pub(super) struct Scored<'a> {
    pub(super) score: f64,
    pub(super) candidate: &'a Value,
}

struct Query<'a> {
    phrase: &'a str,
    terms: Vec<&'a str>,
    role_words: Vec<&'a str>,
    roles: Vec<&'static str>,
}

pub(super) fn rank<'a>(query: &str, candidates: &'a [Value]) -> Vec<Scored<'a>> {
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
