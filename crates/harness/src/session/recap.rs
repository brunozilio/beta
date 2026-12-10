use super::Session;
use super::naming::spoken;
use crate::engine::{Engine, Quick, user};
use sdk::Block;

const SEEN_CHARS: usize = 8_000;

impl Session<'_> {
    pub fn recap(&mut self) -> Result<String, String> {
        if self.messages.is_empty() {
            return Err("there is nothing to recap yet".to_string());
        }
        let seen = format!(
            "<session>\n{}\n</session>",
            spoken(&self.messages, SEEN_CHARS)
        );
        let quick = |engine: &Engine| {
            engine.once(Quick {
                tier: Some("small"),
                system: engine.parts.prompts.recap,
                messages: vec![user(vec![Block::Text(seen.clone())])],
                label: "recap",
            })
        };
        let reply = self.with_engine(quick).map_err(|refusal| refusal.message)?;
        let reply = reply.map_err(|refusal| refusal.message)?;
        let said = reply.trim();
        if said.is_empty() {
            return Err("the model gave no recap; try /recap again".to_string());
        }
        Ok(said.to_string())
    }
}
