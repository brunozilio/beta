use super::{SMALL, asked, spoken, tail};
use harness::Session;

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

fn suggestion_of(reply: &str) -> Option<String> {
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

pub fn suggest(session: &mut Session) -> Result<Option<String>, String> {
    if session.messages().is_empty() && session.ran().is_empty() {
        return Ok(None);
    }
    let said = spoken(session.messages(), SEEN_CHARS);
    let seen = format!("<session>\n{}\n</session>", seen(said, session.ran()));
    let reply = asked(
        session,
        ("suggestion", Some(SMALL)),
        builtin::prompts::SUGGESTER,
        seen,
    )?;
    Ok(suggestion_of(&reply))
}

#[cfg(test)]
mod tests;
