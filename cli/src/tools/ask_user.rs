use super::args;
use json::Value;
use json::schema::{Schema, required};
use sdk::{Question, Tool, ToolCtx};

pub struct AskUser;

const MOST: usize = 4;
const UNATTENDED: &str = "no one can answer questions in this run; decide on your own, say what you assumed, and carry on";

struct Asked {
    header: String,
    text: String,
    choices: Vec<(String, String)>,
    multi: bool,
}

impl Tool for AskUser {
    fn name(&self) -> &'static str {
        "AskUserQuestion"
    }

    fn description(&self) -> &'static str {
        "Ask the person one to four questions at once when you need something from them to go on, each with two to four options. They answer each on its own tab and submit them together; every question also takes an answer they type (Other), which covers something only they know, such as a name or a key. If you recommend an option, make it the first and end its label with (Recommended)."
    }

    fn schema(&self) -> Schema {
        let choice = Schema::Object(vec![
            required(
                "label",
                Schema::String,
                "The text of the option, 1 to 5 words",
            ),
            required("description", Schema::String, "What choosing it means"),
        ]);
        let question = Schema::Object(vec![
            required(
                "question",
                Schema::String,
                "The complete question to ask, ending with a question mark",
            ),
            required(
                "header",
                Schema::String,
                "A very short label shown as a tab, up to 12 characters, such as Library or Auth",
            ),
            required(
                "options",
                Schema::List(Box::new(choice), 2, 4),
                "The choices for this question, two to four; an Other answer is always offered too",
            ),
            required(
                "multiSelect",
                Schema::Boolean,
                "Set to true to allow more than one option to be chosen",
            ),
        ]);
        Schema::Object(vec![required(
            "questions",
            Schema::List(Box::new(question), 1, MOST),
            "Questions to ask the person, one to four",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let asked = questions(input)?;
        if !ctx.front.attended() {
            return Err(UNATTENDED.into());
        }
        let questions: Vec<Question> = asked
            .iter()
            .map(|each| Question {
                header: &each.header,
                text: &each.text,
                choices: &each.choices,
                multi: each.multi,
            })
            .collect();
        let answers = ctx.front.ask(&questions).unwrap_or_default();
        if answers.iter().all(Vec::is_empty) {
            return Err("the person did not answer; continue with your best judgement or stop and say what you need".into());
        }
        let lines: Vec<String> = asked
            .iter()
            .zip(answers.iter().chain(std::iter::repeat(&Vec::new())))
            .map(|(each, picked)| match picked.is_empty() {
                true => format!("{} → no answer", each.text),
                false => format!("{} → {}", each.text, picked.join(", ")),
            })
            .collect();
        Ok(format!("The person answered:\n{}", lines.join("\n")))
    }
}

fn questions(input: &Value) -> Result<Vec<Asked>, String> {
    let items = input
        .get("questions")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .ok_or("questions is missing; pass one to four {question, header, options, multiSelect}")?;
    if items.len() > MOST {
        return Err(format!(
            "{} questions is too many; ask at most {MOST} at once and the rest after the answers",
            items.len()
        ));
    }
    items
        .iter()
        .map(|item| {
            Ok(Asked {
                header: args::filled(item, "header")?.trim().to_string(),
                text: args::filled(item, "question")?.to_string(),
                choices: choices(item)?,
                multi: args::flag(item, "multiSelect"),
            })
        })
        .collect()
}

fn choices(input: &Value) -> Result<Vec<(String, String)>, String> {
    let items = input
        .get("options")
        .and_then(Value::as_array)
        .unwrap_or_default();
    items
        .iter()
        .map(|item| {
            let label = args::filled(item, "label")?;
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            Ok((label.to_string(), description.to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests;
