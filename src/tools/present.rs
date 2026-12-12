use super::args;
use json::Value;
use json::schema::{Schema, required};
use sdk::{Tool, ToolCtx, Verdict};

const MOST: usize = 60_000;
const SKILL: &str = "init";

pub struct Present;

impl Tool for Present {
    fn name(&self) -> &'static str {
        "Present"
    }

    fn description(&self) -> &'static str {
        "While the init skill sets up a repository, show the person an idea or a file you propose (the AGENTS.md, a linter, formatter or test setup, a git hook), whole, in Markdown, and wait for their verdict: approved, or what to change. It works only during init and never in plan mode; a plan, a spec, an epic, a task or test scenarios go to ExitPlanMode."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required(
            "content",
            Schema::String,
            "The whole proposal, in Markdown: each file exactly as it will read",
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
        let content = args::filled(input, "content")?;
        if content.len() > MOST {
            return Err(format!(
                "the proposal has {} characters, more than {MOST}; present it in parts",
                content.len()
            ));
        }
        match ctx.front.review(content) {
            Verdict::Bypass | Verdict::Manual => Ok("The person approved the proposal. Carry it out.".into()),
            Verdict::Change(asked) => Ok(format!(
                "The person did not approve the proposal yet and asked for this change:\n{asked}\n\nRevise it and present it again with Present."
            )),
            Verdict::Dismissed => Err("the person closed the proposal without approving it; do not carry it out, and wait for what they say next".into()),
        }
    }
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
                &args(r##"{"content":"# AGENTS.md\n- Run make check"}"##),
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
        let input = args(r##"{"content":"# AGENTS.md"}"##);
        let changed = Present.run(&rig.ctx(), &input).unwrap();
        assert!(changed.contains("Keep it under 50 lines"));
        assert!(
            Present
                .run(&rig.ctx(), &input)
                .unwrap_err()
                .contains("closed the proposal")
        );
    }
}
