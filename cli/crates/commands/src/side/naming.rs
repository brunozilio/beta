use super::{SMALL, asked, spoken};
use builtin::store::JsonFiles;
use harness::Session;

const TITLE_CHARS: usize = 60;
const SEEN_CHARS: usize = 1_000;

fn line_of(reply: &str) -> Option<String> {
    let start = reply.find('{')?;
    let end = reply.rfind('}')?;
    let value = json::parse(reply.get(start..=end)?).ok()?;
    let title = value.get("title")?.as_str()?;
    let line = title.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

fn title_of(reply: &str) -> Option<String> {
    let line = line_of(reply)?;
    Some(line.chars().take(TITLE_CHARS).collect())
}

pub fn named(session: &mut Session, request: &str, language: &str) -> Result<String, String> {
    let system = match language {
        "" => builtin::prompts::NAMER.to_string(),
        language => format!(
            "{}\n\nWhatever language the request is written in, write the title in {language}.",
            builtin::prompts::NAMER
        ),
    };
    let request = request.replace("</session>", "");
    let seen = format!("<session>\nperson: {}\n</session>", request.trim());
    let reply = asked(session, ("title", Some(SMALL)), &system, seen)?;
    line_of(&reply).ok_or_else(|| "the model gave no title".to_string())
}

pub fn name(session: &mut Session, kept: &JsonFiles) -> Result<String, String> {
    if session.messages().is_empty() {
        return Err("there is nothing to name yet; send a message first".to_string());
    }
    let seen = format!(
        "<session>\n{}\n</session>",
        spoken(session.messages(), SEEN_CHARS)
    );
    let reply = asked(
        session,
        ("title", Some(SMALL)),
        builtin::prompts::NAMER,
        seen,
    )?;
    let title =
        title_of(&reply).ok_or_else(|| "the model gave no title; try /rename again".to_string())?;
    kept.set_title(session.id(), &title)
}

#[cfg(test)]
mod tests;
