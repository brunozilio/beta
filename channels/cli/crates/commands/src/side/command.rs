use super::SMALL;
use super::suggest::unquoted;
use harness::Session;
use sdk::Platform;

const MOST_CHARS: usize = 500;
const FENCE: &str = "```";
const PROMPT_SIGNS: [&str; 3] = ["!", "$ ", "% "];

fn command_of(reply: &str) -> Option<String> {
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

pub fn command_for(
    session: &mut Session,
    (platform, previous, request): (&Platform, Option<&str>, &str),
) -> Result<Option<String>, String> {
    let request = request.trim();
    if request.is_empty() {
        return Ok(None);
    }
    let platform = format!("{} {}", platform.os, platform.arch);
    let text = asked(&platform, previous, request);
    let reply = super::asked(
        session,
        ("command", Some(SMALL)),
        builtin::prompts::COMMANDER,
        text,
    )?;
    Ok(command_of(&reply))
}

#[cfg(test)]
mod tests;
