use super::args;
use json::Value;
use json::schema::{Schema, required};
use sdk::{Tool, ToolCtx, Verdict};

const MOST: usize = 60_000;
const FILES: usize = 40;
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
        let size: usize = pages.iter().map(|(_, text)| text.len()).sum();
        if size > MOST {
            return Err(format!(
                "the proposal has {size} characters, more than {MOST}; present it in parts"
            ));
        }
        match ctx.front.review_pages(&pages) {
            Verdict::Bypass | Verdict::Manual => Ok("The person approved the proposal. Carry it out.".into()),
            Verdict::Change(asked) => Ok(format!(
                "The person did not approve the proposal yet and asked for this change:\n{asked}\n\nRevise it and present it again with Present."
            )),
            Verdict::Dismissed => Err("the person closed the proposal without approving it; do not carry it out, and wait for what they say next".into()),
        }
    }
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
mod tests {
    use super::*;
    use sdk::front::MANUAL;
    use testkit::{Rig, args};

    #[test]
    fn an_approved_proposal_says_to_carry_it_out_and_belongs_to_init() {
        let rig = Rig::new().person_answers(Some(vec![vec![MANUAL.to_string()]]));
        let said = Present
            .run(
                &rig.ctx(),
                &args(
                    r##"{"documents":[{"title":"orders/AGENTS.md","content":"# AGENTS.md\n- Run make check"}]}"##,
                ),
            )
            .unwrap();
        assert!(said.contains("approved the proposal"));
        assert_eq!(Present.skill(), Some("init"));
        assert!(!Present.read_only() && !Present.edits());
    }

    #[test]
    fn a_change_asked_or_a_closed_panel_is_said_back() {
        let rig = Rig::new()
            .person_answers(Some(vec![vec!["Keep it under 50 lines".to_string()]]))
            .person_answers(None);
        let input = args(r##"{"documents":[{"title":"AGENTS.md","content":"# AGENTS.md"}]}"##);
        let changed = Present.run(&rig.ctx(), &input).unwrap();
        assert!(changed.contains("Keep it under 50 lines"));
        assert!(
            Present
                .run(&rig.ctx(), &input)
                .unwrap_err()
                .contains("closed the proposal")
        );
    }

    #[test]
    fn every_file_reaches_the_panel_as_its_own_tab() {
        let rig = Rig::new().person_answers(Some(vec![vec![MANUAL.to_string()]]));
        let input = args(
            r##"{"documents":[{"title":"orders/AGENTS.md","content":"# Orders"},{"title":"orders/.githooks/pre-commit","content":"mvn -q verify"}]}"##,
        );
        Present.run(&rig.ctx(), &input).unwrap();
        let asked = rig.front.questions.lock().unwrap()[0].1.clone();
        assert!(asked.contains("## orders/AGENTS.md\n\n# Orders"), "{asked}");
        assert!(asked.contains("## orders/.githooks/pre-commit\n\nmvn -q verify"));
        assert!(
            Present
                .run(&rig.ctx(), &args(r#"{"documents":[]}"#))
                .unwrap_err()
                .contains("one {title, content} per file")
        );
    }
}
