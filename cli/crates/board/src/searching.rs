use crate::board::Board;
use crate::card::Card;
use crate::routes::{Call, Told, refuse};
use crate::value::{object, string, text};
use crate::web::asked;
use json::Value;

const MOST: usize = 50;
const FEWEST: usize = 2;
const LONGEST: usize = 200;
const BEFORE: usize = 40;
const AFTER: usize = 100;
const SPOKEN: [(&str, &str); 6] = [
    ("user", "text"),
    ("text", "text"),
    ("result", "text"),
    ("error", "text"),
    ("plan", "plan"),
    ("verdict", "said"),
];

fn bare(letter: char) -> char {
    let letter = letter.to_lowercase().next().unwrap_or(letter);
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        letter if letter.is_whitespace() => ' ',
        letter => letter,
    }
}

fn plain(words: &str) -> Vec<char> {
    words.chars().map(bare).collect()
}

fn piece(words: &str, wanted: &[char]) -> Option<String> {
    let at = plain(words)
        .windows(wanted.len())
        .position(|window| window == wanted)?;
    let from = at.saturating_sub(BEFORE);
    let until = at + wanted.len() + AFTER;
    let all = words.chars().count();
    let shown: String = words.chars().skip(from).take(until - from).collect();
    let shown = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    let lead = if from > 0 { "…" } else { "" };
    let tail = if until < all { "…" } else { "" };
    Some(format!("{lead}{shown}{tail}"))
}

fn found(card: &Card, wanted: &[char]) -> Option<String> {
    let named = ["title", "key"].iter();
    if named
        .into_iter()
        .any(|name| piece(card.text(name), wanted).is_some())
    {
        return Some(String::new());
    }
    let said = card.items().iter().rev().find_map(|item| {
        let kind = text(item, "kind");
        let (_, field) = SPOKEN.iter().find(|(each, _)| *each == kind)?;
        piece(text(item, field), wanted)
    });
    said.or_else(|| piece(card.text("description"), wanted))
}

impl Board {
    pub(crate) fn searched(&self, call: &Call) -> Told {
        let words = asked(call.query, "words").unwrap_or_default();
        let wanted = plain(words.trim());
        if !(FEWEST..=LONGEST).contains(&wanted.len()) {
            let why = format!("search for {FEWEST} to {LONGEST} characters");
            return Err(refuse(400, &why));
        }
        let mut hits = self.flow.store.look(|cards| {
            let seen = cards.iter().filter(|card| call.person.sees(card));
            let each =
                |card: &Card| Some((card.updated(), card.id().to_string(), found(card, &wanted)?));
            seen.filter_map(each).collect::<Vec<_>>()
        });
        hits.sort_by(|one, two| two.0.total_cmp(&one.0));
        let shown = hits
            .into_iter()
            .take(MOST)
            .map(|(_, id, said)| object(vec![("id", string(id)), ("said", string(said))]));
        Ok(object(vec![("found", Value::Array(shown.collect()))]))
    }
}

#[cfg(test)]
mod tests;
