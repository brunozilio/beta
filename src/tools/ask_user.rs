use super::args;
use super::audit::{self, Gate};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Question, Tool, ToolCtx};

pub struct AskUser;

impl Tool for AskUser {
    fn name(&self) -> &'static str {
        "ask_user"
    }

    fn description(&self) -> &'static str {
        "Ask the person a question with a few choices when you cannot decide without them. At a gate of the task flow pass `gate`, `task` and `evidence`: the files are hashed and shown with the question, and the answer is kept in the task's audit trail."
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
            optional(
                "gate",
                Schema::String,
                "The gate this question is: story, spec, scenarios, plan or another name the flow gives",
            ),
            optional("task", Schema::String, "The task id, required with gate"),
            optional(
                "evidence",
                Schema::List(Box::new(Schema::String), 0, 20),
                "The files being approved, required with gate",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let asked = args::filled(input, "question")?;
        let choices = choices(input)?;
        let gate = input
            .get("gate")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let (task, hashes) = match gate {
            "" => ("", Vec::new()),
            _ => gated(ctx, input)?,
        };
        let shown = shown(asked, &hashes);
        let question = Question {
            text: &shown,
            choices: &choices,
            multi: args::flag(input, "multi"),
        };
        let picked = match ctx.front.ask(&question) {
            Some(picked) if !picked.is_empty() => picked,
            _ => return Err("the person did not answer; continue with your best judgement or stop and say what you need".into()),
        };
        let chose = format!("The person chose: {}", picked.join(", "));
        if gate.is_empty() {
            return Ok(chose);
        }
        let kept = audit::record(
            ctx,
            &Gate {
                gate,
                task,
                question: &shown,
                answer: &picked,
                evidence: &hashes,
            },
        )?;
        Ok(format!("{chose}. Kept in the audit trail, {kept}."))
    }
}

type Hashes = Vec<(String, String)>;

fn gated<'a>(ctx: &ToolCtx, input: &'a Value) -> Result<(&'a str, Hashes), String> {
    let task = audit::task_id(input.get("task").and_then(Value::as_str).unwrap_or(""))?;
    let paths: Vec<String> = input
        .get("evidence")
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    if paths.is_empty() {
        return Err("a gate needs evidence: pass the paths of the files being approved".into());
    }
    Ok((task, audit::evidence(ctx, &paths)?))
}

fn shown(asked: &str, hashes: &[(String, String)]) -> String {
    let mut text = asked.to_string();
    for (path, hash) in hashes {
        text.push_str(&format!(
            "\n{path}  sha256 {}",
            hash.get(..12).unwrap_or(hash)
        ));
    }
    text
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
    use sdk::ports::Files;
    use testkit::{Rig, args};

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
    fn a_gate_shows_the_hash_of_each_file_and_keeps_the_answer_in_the_audit_trail() {
        let rig = Rig::new()
            .with_file("/work/spec.md", "spec")
            .person_answers(Some(vec!["Approve".into()]));
        let input = args(
            r#"{"question":"Approve?","choices":[{"label":"Approve","description":""}],"gate":"spec","task":"ABC-1","evidence":["spec.md"]}"#,
        );
        let out = AskUser.run(&rig.ctx(), &input).unwrap();
        assert!(
            out.ends_with("Kept in the audit trail, .beta/audit/ABC-1.jsonl."),
            "{out}"
        );
        let asked = rig.front.questions.lock().unwrap();
        let hash = encoding::sha256::sha256_hex(b"spec");
        assert_eq!(
            asked[0].0,
            format!("Approve?\nspec.md  sha256 {}", &hash[..12])
        );
        let kept = rig.files.read("/work/.beta/audit/ABC-1.jsonl").unwrap();
        assert!(
            kept.contains(&hash) && kept.contains(r#""answer":["Approve"]"#),
            "{kept}"
        );
    }

    #[test]
    fn a_gate_without_a_task_or_files_is_refused_before_asking() {
        let rig = Rig::new().person_answers(Some(vec!["A".into()]));
        let base = r#""question":"Q","choices":[{"label":"A","description":""}],"gate":"spec""#;
        let missing = AskUser.run(
            &rig.ctx(),
            &args(&format!("{{{base},\"evidence\":[\"x\"]}}")),
        );
        assert!(missing.unwrap_err().contains("not a task id"));
        let empty = AskUser.run(&rig.ctx(), &args(&format!("{{{base},\"task\":\"T-1\"}}")));
        assert!(empty.unwrap_err().contains("needs evidence"));
        assert!(rig.front.questions.lock().unwrap().is_empty());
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
