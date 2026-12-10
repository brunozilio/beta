use super::Session;
use super::naming::spoken;
use crate::engine::{Engine, Quick, user};
use sdk::Block;

const SEEN_CHARS: usize = 4_000;
const MOST_WORDS: usize = 12;

pub(super) fn suggestion_of(reply: &str) -> Option<String> {
    let said = reply
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '`')
        .trim();
    let words = said.split_whitespace().count();
    let fits = !said.is_empty() && !said.contains('\n') && words <= MOST_WORDS;
    fits.then(|| said.to_string())
}

impl Session<'_> {
    pub fn suggesting(&self) -> bool {
        !self.saved.unsuggested
    }

    pub fn set_suggesting(&mut self, on: bool) -> Result<(), String> {
        self.saved.unsuggested = !on;
        self.save()
    }

    pub fn suggest(&mut self) -> Result<Option<String>, String> {
        if self.messages.is_empty() {
            return Ok(None);
        }
        let seen = format!(
            "<session>\n{}\n</session>",
            spoken(&self.messages, SEEN_CHARS)
        );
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
mod tests {
    use super::suggestion_of;

    #[test]
    fn a_suggestion_is_one_short_line_or_nothing() {
        assert_eq!(
            suggestion_of(" \"run the tests\"\n").as_deref(),
            Some("run the tests")
        );
        assert_eq!(suggestion_of(""), None);
        assert_eq!(suggestion_of("run the tests\nthen commit"), None);
        assert_eq!(suggestion_of(&"word ".repeat(13)), None);
    }
}
