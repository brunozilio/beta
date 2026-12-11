use super::Session;
use crate::engine::{Quick, user};
use sdk::{Block, Message, Role};

const TITLE_CHARS: usize = 60;
const SEEN_CHARS: usize = 1_000;

pub(super) fn spoken(messages: &[Message], seen: usize) -> String {
    let text = |message: &Message| {
        let words = message.blocks.iter().filter_map(|block| match block {
            Block::Text(text) => Some(text.as_str()),
            _ => None,
        });
        let who = if message.role == Role::User {
            "person"
        } else {
            "agent"
        };
        format!("{who}: {}", words.collect::<Vec<_>>().join("\n"))
    };
    let all: Vec<String> = messages.iter().map(text).collect();
    tail(&all.join("\n\n"), seen)
}

pub(super) fn tail(text: &str, seen: usize) -> String {
    let skip = text.chars().count().saturating_sub(seen);
    text.chars().skip(skip).collect()
}

pub(super) fn title_of(reply: &str) -> Option<String> {
    let start = reply.find('{')?;
    let end = reply.rfind('}')?;
    let value = json::parse(reply.get(start..=end)?).ok()?;
    let title = value.get("title")?.as_str()?;
    let line = title.lines().next()?.trim();
    let kept: String = line.chars().take(TITLE_CHARS).collect();
    (!kept.is_empty()).then_some(kept)
}

impl Session<'_> {
    pub fn name(&mut self, title: Option<&str>) -> Result<String, String> {
        let chosen = match title.map(str::trim).filter(|title| !title.is_empty()) {
            Some(title) => title.chars().take(TITLE_CHARS).collect(),
            None => self.named()?,
        };
        self.log().title(&self.id, &chosen)?;
        Ok(chosen)
    }

    fn named(&mut self) -> Result<String, String> {
        if self.messages.is_empty() {
            return Err("there is nothing to name yet; send a message first".to_string());
        }
        let seen = format!(
            "<session>\n{}\n</session>",
            spoken(&self.messages, SEEN_CHARS)
        );
        let quick = |engine: &crate::engine::Engine| {
            engine.once(Quick {
                tier: Some("small"),
                system: engine.parts.prompts.namer,
                messages: vec![user(vec![Block::Text(seen.clone())])],
                label: "title",
            })
        };
        let reply = self.with_engine(quick).map_err(|refusal| refusal.message)?;
        let reply = reply.map_err(|refusal| refusal.message)?;
        title_of(&reply).ok_or_else(|| "the model gave no title; try /rename again".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::title_of;

    #[test]
    fn the_title_is_read_from_the_json_and_kept_to_one_short_line() {
        assert_eq!(
            title_of("Sure: {\"title\": \"Kiro sign-in\"}").as_deref(),
            Some("Kiro sign-in")
        );
        assert_eq!(title_of("{\"title\": \"  \"}"), None);
        assert_eq!(title_of("no json"), None);
        let long = format!("{{\"title\": \"{}\\nmore\"}}", "a".repeat(80));
        assert_eq!(title_of(&long).map(|t| t.len()), Some(60));
    }
}
