use super::{SMALL, asked, spoken};
use builtin::prompts::{NAMER, ONLY_TITLE, PRIORITIZER};
use builtin::store::JsonFiles;
use harness::Session;

const TITLE_CHARS: usize = 60;
const SEEN_CHARS: usize = 1_000;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub title: String,
    pub priority: String,
}

fn read(reply: &str) -> Option<Named> {
    let start = reply.find('{')?;
    let end = reply.rfind('}')?;
    let value = json::parse(reply.get(start..=end)?).ok()?;
    let line = |name: &str| {
        let text = value.get(name).and_then(json::Value::as_str);
        let line = text.and_then(|text| text.lines().next());
        line.unwrap_or_default().trim().to_string()
    };
    Some(Named {
        title: line("title"),
        priority: line("priority"),
    })
}

fn line_of(reply: &str) -> Option<String> {
    let title = read(reply)?.title;
    (!title.is_empty()).then_some(title)
}

fn title_of(reply: &str) -> Option<String> {
    let line = line_of(reply)?;
    Some(line.chars().take(TITLE_CHARS).collect())
}

fn asking(language: &str) -> String {
    let namer = NAMER.strip_suffix(ONLY_TITLE).unwrap_or(NAMER).trim_end();
    let spoken = match language {
        "" => String::new(),
        language => format!(
            "\n\nWhatever language the request is written in, write the title in {language}."
        ),
    };
    format!("{namer}{spoken}\n\n{PRIORITIZER}")
}

pub fn named(session: &mut Session, request: &str, language: &str) -> Result<Named, String> {
    let request = request.replace("</session>", "");
    let seen = format!("<session>\nperson: {}\n</session>", request.trim());
    let reply = asked(session, ("title", Some(SMALL)), &asking(language), seen)?;
    read(&reply).ok_or_else(|| "the model gave no title".to_string())
}

pub fn name(session: &mut Session, kept: &JsonFiles) -> Result<String, String> {
    if session.messages().is_empty() {
        return Err("there is nothing to name yet; send a message first".to_string());
    }
    let seen = format!(
        "<session>\n{}\n</session>",
        spoken(session.messages(), SEEN_CHARS)
    );
    let reply = asked(session, ("title", Some(SMALL)), NAMER, seen)?;
    let title =
        title_of(&reply).ok_or_else(|| "the model gave no title; try /rename again".to_string())?;
    kept.set_title(session.id(), &title)
}

#[cfg(test)]
mod tests;
