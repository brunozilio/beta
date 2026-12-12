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
mod tests {
    use super::*;
    use testkit::{Rig, args};

    const INPUT: &str = r#"{"questions":[{"header":"Pick","question":"Which?","options":[{"label":"A","description":"first"},{"label":"B","description":"second"}],"multiSelect":true}]}"#;

    const TWO: &str = r#"{"questions":[{"header":"Stack","question":"Which stack?","options":[{"label":"Rust","description":""},{"label":"Go","description":""}],"multiSelect":false},{"header":"Store","question":"Which store?","options":[{"label":"SQLite","description":""},{"label":"Postgres","description":""}],"multiSelect":false}]}"#;

    fn answers(picked: &[&[&str]]) -> Option<Vec<Vec<String>>> {
        let each = |labels: &&[&str]| labels.iter().map(|label| label.to_string()).collect();
        Some(picked.iter().map(each).collect())
    }

    #[test]
    fn asks_through_the_front_and_returns_the_pick() {
        let rig = Rig::new().person_answers(answers(&[&["B"]]));
        let out = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap();
        assert_eq!(out, "The person answered:\nWhich? → B");
        let asked = rig.front.questions.lock().unwrap();
        assert_eq!(asked[0].0, "Pick");
        assert_eq!(asked[0].1, "Which?");
        assert_eq!(asked[0].2[1], ("B".to_string(), "second".to_string()));
        assert!(asked[0].3);
    }

    #[test]
    fn several_questions_are_asked_together_and_each_answer_is_named() {
        let rig = Rig::new().person_answers(answers(&[&["Rust"], &[]]));
        let out = AskUser.run(&rig.ctx(), &args(TWO)).unwrap();
        assert_eq!(
            out,
            "The person answered:\nWhich stack? → Rust\nWhich store? → no answer"
        );
        assert_eq!(rig.front.questions.lock().unwrap().len(), 2);
    }

    #[test]
    fn with_no_one_to_answer_the_model_is_told_to_decide_on_its_own() {
        let rig = Rig::new().alone();
        let err = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap_err();
        assert!(err.contains("decide on your own"), "{err}");
        assert!(rig.front.questions.lock().unwrap().is_empty());
    }

    #[test]
    fn no_answer_tells_the_model_what_to_do() {
        let rig = Rig::new().person_answers(None);
        let err = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap_err();
        assert!(err.contains("did not answer"));
    }

    #[test]
    fn a_typed_answer_comes_back_as_written() {
        let rig = Rig::new().person_answers(answers(&[&["Portal do Cliente"]]));
        let out = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap();
        assert_eq!(out, "The person answered:\nWhich? → Portal do Cliente");
    }

    #[test]
    fn too_many_questions_or_none_say_what_to_pass() {
        let rig = Rig::new();
        let one = r#"{"header":"Q","question":"Q","options":[{"label":"a","description":""},{"label":"b","description":""}],"multiSelect":false}"#;
        let five = format!(r#"{{"questions":[{}]}}"#, [one; 5].join(","));
        let err = AskUser.run(&rig.ctx(), &args(&five)).unwrap_err();
        assert!(err.contains("at most 4"), "{err}");
        let err = AskUser
            .run(&rig.ctx(), &args(r#"{"question":"Q"}"#))
            .unwrap_err();
        assert!(err.contains("questions is missing"), "{err}");
        assert!(rig.front.questions.lock().unwrap().is_empty());
    }

    #[test]
    fn a_choice_without_a_label_is_refused() {
        let rig = Rig::new();
        let err = AskUser
            .run(
                &rig.ctx(),
                &args(r#"{"questions":[{"header":"Q","question":"Q","options":[{"label":""},{"label":"b"}],"multiSelect":false}]}"#),
            )
            .unwrap_err();
        assert!(err.contains("label is empty"));
    }

    #[test]
    fn is_read_only() {
        assert!(AskUser.read_only());
    }
}
