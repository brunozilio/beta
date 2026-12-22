use builtin::tools::args;
use builtin::tools::review::{Verdict, review};
use json::Value;
use json::schema::{Schema, required};
use sdk::{Tool, ToolCtx};

const MOST: usize = 60_000;
const FILES: usize = 40;
const MARKS: [&str; 4] = ["TODO", "TBD", "FIXME", "XXX"];
const PHRASES: [&str; 4] = ["ask the team", "to be defined", "to be confirmed", "???"];
const SKILL: &str = "init";

pub struct Present;

impl Tool for Present {
    fn name(&self) -> &'static str {
        "Present"
    }

    fn description(&self) -> &'static str {
        "While the init skill sets up repositories, show the person what you propose, one document per file (each AGENTS.md, a linter, formatter or test setup, a git hook), each whole and exactly as it will be written, in Markdown, and wait for their verdict on all of them: approved, or what to change. Each document opens in its own tab, titled with its repository and path. It works only during init and never in plan mode; a plan, a spec, an epic, a task or test scenarios go to ExitPlanMode."
    }

    fn schema(&self) -> Schema {
        let document = Schema::Object(vec![
            required(
                "title",
                Schema::String,
                "The tab's name: the repository and the file, such as orders/AGENTS.md",
            ),
            required(
                "content",
                Schema::String,
                "The file exactly as it will read, in Markdown, or a diff when it changes one",
            ),
        ]);
        Schema::Object(vec![required(
            "documents",
            Schema::List(Box::new(document), 1, FILES),
            "Every file of the proposal, one per tab, in the order to read them",
        )])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn edits(&self) -> bool {
        false
    }

    fn skill(&self) -> Option<&'static str> {
        Some(SKILL)
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let pages = documents(input)?;
        for (title, text) in &pages {
            if let Some(left) = unfinished(text) {
                return Err(format!(
                    "{title} still holds \"{left}\": a file is presented finished. Fill it from what you read, ask the person with AskUserQuestion, or leave that line out, then present again"
                ));
            }
        }
        let size: usize = pages.iter().map(|(_, text)| text.len()).sum();
        if size > MOST {
            return Err(format!(
                "the proposal has {size} characters, more than {MOST}; present it in parts"
            ));
        }
        match review(ctx.front, &pages) {
            Verdict::Bypass | Verdict::Manual => Ok("The person approved the proposal. Carry it out.".into()),
            Verdict::Change(asked) | Verdict::Edited(asked) => Ok(format!(
                "The person did not approve the proposal yet and asked for this change:\n{asked}\n\nRevise it and present it again with Present."
            )),
            Verdict::Dismissed => Err("the person closed the proposal without approving it; do not carry it out, and wait for what they say next".into()),
        }
    }
}

fn unfinished(text: &str) -> Option<&'static str> {
    let words: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let lower = text.to_lowercase();
    MARKS
        .into_iter()
        .find(|mark| words.contains(mark))
        .or_else(|| PHRASES.into_iter().find(|phrase| lower.contains(phrase)))
}

fn documents(input: &Value) -> Result<Vec<(String, String)>, String> {
    let items = input
        .get("documents")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .ok_or("documents is missing; pass one {title, content} per file")?;
    if items.len() > FILES {
        return Err(format!(
            "{} documents is too many; present at most {FILES} at once and the rest after the verdict",
            items.len()
        ));
    }
    items
        .iter()
        .map(|item| {
            Ok((
                args::filled(item, "title")?.trim().to_string(),
                args::filled(item, "content")?.to_string(),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
