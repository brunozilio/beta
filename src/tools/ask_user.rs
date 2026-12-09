use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Question, Tool, ToolCtx};

pub struct AskUser;

impl Tool for AskUser {
    fn name(&self) -> &'static str {
        "ask_user"
    }

    fn description(&self) -> &'static str {
        "Ask the person a question with a few choices when you cannot decide without them."
    }

    fn schema(&self) -> Schema {
        let choice = Schema::Object(vec![
            required("label", Schema::String, "Short text of the choice"),
            required("description", Schema::String, "What choosing it means"),
        ]);
        Schema::Object(vec![
            required("question", Schema::String, "The question to ask"),
            required(
                "choices",
                Schema::List(Box::new(choice), 1, 8),
                "The options to offer",
            ),
            optional("multi", Schema::Boolean, "Allow more than one choice"),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let text = args::filled(input, "question")?;
        let choices = choices(input)?;
        let question = Question {
            text,
            choices: &choices,
            multi: args::flag(input, "multi"),
        };
        match ctx.front.ask(&question) {
            Some(picked) if !picked.is_empty() => Ok(format!("The person chose: {}", picked.join(", "))),
            _ => Err("the person did not answer; continue with your best judgement or stop and say what you need".into()),
        }
    }
}

fn choices(input: &Value) -> Result<Vec<(String, String)>, String> {
    let items = input
        .get("choices")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .ok_or("choices is missing; pass at least one {label, description}")?;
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
    use crate::tools::testing::{Rig, args};

    const INPUT: &str = r#"{"question":"Which?","choices":[{"label":"A","description":"first"},{"label":"B","description":"second"}],"multi":true}"#;

    #[test]
    fn asks_through_the_front_and_returns_the_pick() {
        let rig = Rig::new().person_answers(Some(vec!["B".into()]));
        let out = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap();
        assert_eq!(out, "The person chose: B");
        let asked = rig.front.questions.lock().unwrap();
        assert_eq!(asked[0].0, "Which?");
        assert_eq!(asked[0].1[1], ("B".to_string(), "second".to_string()));
        assert!(asked[0].2);
    }

    #[test]
    fn no_answer_tells_the_model_what_to_do() {
        let rig = Rig::new().person_answers(None);
        let err = AskUser.run(&rig.ctx(), &args(INPUT)).unwrap_err();
        assert!(err.contains("did not answer"));
    }

    #[test]
    fn missing_choices_say_what_to_pass() {
        let rig = Rig::new();
        let err = AskUser
            .run(&rig.ctx(), &args(r#"{"question":"Q"}"#))
            .unwrap_err();
        assert!(err.contains("pass at least one"));
        assert!(rig.front.questions.lock().unwrap().is_empty());
    }

    #[test]
    fn a_choice_without_a_label_is_refused() {
        let rig = Rig::new();
        let err = AskUser
            .run(
                &rig.ctx(),
                &args(r#"{"question":"Q","choices":[{"label":""}]}"#),
            )
            .unwrap_err();
        assert!(err.contains("label is empty"));
    }

    #[test]
    fn is_read_only() {
        assert!(AskUser.read_only());
    }
}
