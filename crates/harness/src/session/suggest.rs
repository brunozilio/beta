use super::Session;
use super::naming::{spoken, tail};
use crate::engine::{Engine, Quick, user};
use sdk::Block;

const SEEN_CHARS: usize = 4_000;
const RAN_CHARS: usize = 1_500;
const MOST_WORDS: usize = 12;
const QUOTES: [char; 3] = ['"', '\'', '`'];

pub(super) fn unquoted(said: &str) -> &str {
    let quoted = QUOTES.iter().find_map(|&quote| {
        said.strip_prefix(quote)
            .and_then(|inner| inner.strip_suffix(quote))
    });
    quoted.unwrap_or(said).trim()
}

pub(super) fn suggestion_of(reply: &str) -> Option<String> {
    let said = unquoted(reply.trim());
    let words = said.split_whitespace().count();
    let fits = !said.is_empty() && !said.contains('\n') && words <= MOST_WORDS;
    fits.then(|| said.to_string())
}

fn seen(said: String, ran: &[String]) -> String {
    let ran = ran
        .iter()
        .map(|entry| format!("person: {}", sdk::cut(entry, RAN_CHARS, "")));
    let all: Vec<String> = std::iter::once(said)
        .filter(|said| !said.is_empty())
        .chain(ran)
        .collect();
    tail(&all.join("\n\n"), SEEN_CHARS)
}

impl Session<'_> {
    pub fn suggesting(&self) -> bool {
        self.saved.suggest
    }

    pub fn set_suggesting(&mut self, on: bool) -> Result<(), String> {
        self.saved.suggest = on;
        self.save()
    }

    pub fn suggest(&mut self) -> Result<Option<String>, String> {
        if self.messages.is_empty() && self.ran.is_empty() {
            return Ok(None);
        }
        let said = spoken(&self.messages, SEEN_CHARS);
        let seen = format!("<session>\n{}\n</session>", seen(said, &self.ran));
        let quick = |engine: &Engine| {
            engine.once(Quick {
                tier: Some("small"),
                system: engine.parts.prompts.suggester,
                messages: vec![user(vec![Block::Text(seen.clone())])],
                label: "suggestion",
            })
        };
        let reply = self.with_engine(quick).map_err(|refusal| refusal.message)?;
        let reply = reply.map_err(|refusal| refusal.message)?;
        Ok(suggestion_of(&reply))
    }
}

#[cfg(test)]
mod tests;
