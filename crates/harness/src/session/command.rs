use super::Session;
use super::suggest::unquoted;
use crate::engine::{Engine, Quick, user};
use sdk::Block;

const MOST_CHARS: usize = 500;
const FENCE: &str = "```";
const PROMPT_SIGNS: [&str; 3] = ["!", "$ ", "% "];

pub(super) fn command_of(reply: &str) -> Option<String> {
    let lines: Vec<&str> = reply
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(FENCE))
        .collect();
    let [line] = lines.as_slice() else {
        return None;
    };
    let said = unquoted(line);
    let bare = PROMPT_SIGNS
        .iter()
        .find_map(|sign| said.strip_prefix(sign))
        .unwrap_or(said)
        .trim();
    let fits = !bare.is_empty() && bare.chars().count() <= MOST_CHARS;
    fits.then(|| bare.to_string())
}

fn asked(platform: &str, previous: Option<&str>, request: &str) -> String {
    let previous = previous
        .map(|command| format!("<previous>{command}</previous>\n"))
        .unwrap_or_default();
    format!("<platform>{platform}</platform>\n{previous}<request>{request}</request>")
}

impl Session<'_> {
    pub fn command_for(&mut self, request: &str) -> Result<Option<String>, String> {
        let request = request.trim();
        if request.is_empty() {
            return Ok(None);
        }
        let platform = &self.host.platform;
        let platform = format!("{} {}", platform.os, platform.arch);
        let text = asked(&platform, self.commanded.as_deref(), request);
        let quick = |engine: &Engine| {
            engine.once(Quick {
                tier: Some("small"),
                system: engine.parts.prompts.commander,
                messages: vec![user(vec![Block::Text(text.clone())])],
                label: "command",
            })
        };
        let reply = self.with_engine(quick).map_err(|refusal| refusal.message)?;
        let reply = reply.map_err(|refusal| refusal.message)?;
        Ok(command_of(&reply))
    }
}

#[cfg(test)]
mod tests;
