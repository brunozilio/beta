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
        let command = command_of(&reply);
        if command.is_some() {
            self.commanded.clone_from(&command);
        }
        Ok(command)
    }
}

#[cfg(test)]
mod tests {
    use super::{asked, command_of};

    #[test]
    fn a_command_is_one_line_without_fences_quotes_or_a_prompt_sign() {
        assert_eq!(
            command_of("```sh\ncurl -s ifconfig.me\n```").as_deref(),
            Some("curl -s ifconfig.me")
        );
        assert_eq!(
            command_of("`!curl ifconfig.me`").as_deref(),
            Some("curl ifconfig.me")
        );
        assert_eq!(
            command_of("$ ls -la | grep \"x\"").as_deref(),
            Some("ls -la | grep \"x\"")
        );
        assert_eq!(command_of(""), None);
        assert_eq!(command_of("cd src\nls"), None);
        assert_eq!(command_of(&"a".repeat(501)), None);
    }

    #[test]
    fn the_previous_command_goes_before_the_request_only_when_there_is_one() {
        assert_eq!(
            asked("macos aarch64", None, "my ip"),
            "<platform>macos aarch64</platform>\n<request>my ip</request>"
        );
        assert_eq!(
            asked("linux x86_64", Some("curl ifconfig.me"), "plain"),
            "<platform>linux x86_64</platform>\n<previous>curl ifconfig.me</previous>\n<request>plain</request>"
        );
    }
}
