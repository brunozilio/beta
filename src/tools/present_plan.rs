use super::args;
use json::Value;
use json::schema::{Schema, required};
use sdk::{Tool, ToolCtx, Verdict};

pub struct PresentPlan;

const MOST: usize = 60_000;

impl Tool for PresentPlan {
    fn name(&self) -> &'static str {
        "ExitPlanMode"
    }

    fn description(&self) -> &'static str {
        "Present for the person's approval the plan you made in plan mode, or a spec, an epic, a story, a task or test scenarios you wrote, whole, in a panel over the conversation, and wait for their verdict: approved, or what to change. In plan mode it is how you leave planning, once approved. Pass the full text in Markdown, never a summary or a path. Use it instead of asking for approval in your reply or with AskUserQuestion, and ask the open questions with AskUserQuestion before it."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required(
            "plan",
            Schema::String,
            "The whole plan or document, in Markdown",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let plan = args::filled(input, "plan")?;
        if plan.len() > MOST {
            return Err(format!(
                "the plan has {} characters, more than {MOST}; shorten it or point to the longer documents from it",
                plan.len()
            ));
        }
        match ctx.front.review(plan) {
            Verdict::Bypass => Ok("The person approved the plan and chose to go on without permission prompts for the rest of the session. Carry it out.".into()),
            Verdict::Manual => Ok("The person approved the plan and will approve each edit. Carry it out.".into()),
            Verdict::Change(asked) => Ok(format!(
                "The person did not approve the plan yet and asked for this change:\n{asked}\n\nRevise the plan and present it again with ExitPlanMode."
            )),
            Verdict::Dismissed => Err("the person closed the plan without approving it; do not carry it out, and wait for what they say next".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::front::{BYPASS, MANUAL};
    use testkit::{Rig, args};

    fn picked(answer: &str) -> Option<Vec<Vec<String>>> {
        Some(vec![vec![answer.to_string()]])
    }

    const PLAN: &str = r##"{"plan":"# Plan\n1. Add the route"}"##;

    #[test]
    fn the_whole_plan_goes_to_the_person_and_an_approval_says_to_carry_it_out() {
        let rig = Rig::new().person_answers(picked(MANUAL));
        let out = PresentPlan.run(&rig.ctx(), &args(PLAN)).unwrap();
        assert!(
            out.contains("approved") && out.contains("each edit"),
            "{out}"
        );
        let asked = rig.front.questions.lock().unwrap();
        assert_eq!(asked[0].1, "# Plan\n1. Add the route");
    }

    #[test]
    fn the_bypass_choice_says_no_more_prompts_will_come() {
        let rig = Rig::new().person_answers(picked(BYPASS));
        let out = PresentPlan.run(&rig.ctx(), &args(PLAN)).unwrap();
        assert!(out.contains("without permission prompts"), "{out}");
    }

    #[test]
    fn a_requested_change_comes_back_with_the_ask_to_present_again() {
        let rig = Rig::new().person_answers(picked("Split step 1"));
        let out = PresentPlan.run(&rig.ctx(), &args(PLAN)).unwrap();
        assert!(out.contains("Split step 1"), "{out}");
        assert!(out.contains("present it again with ExitPlanMode"), "{out}");
    }

    #[test]
    fn a_closed_plan_is_not_carried_out() {
        let rig = Rig::new().person_answers(None);
        let err = PresentPlan.run(&rig.ctx(), &args(PLAN)).unwrap_err();
        assert!(err.contains("do not carry it out"), "{err}");
    }

    #[test]
    fn an_empty_or_huge_plan_is_refused_before_the_person_sees_it() {
        let rig = Rig::new();
        assert!(
            PresentPlan
                .run(&rig.ctx(), &args(r#"{"plan":" "}"#))
                .is_err()
        );
        let huge = format!(r#"{{"plan":"{}"}}"#, "x".repeat(MOST + 1));
        let err = PresentPlan.run(&rig.ctx(), &args(&huge)).unwrap_err();
        assert!(err.contains("shorten it"), "{err}");
        assert!(rig.front.questions.lock().unwrap().is_empty());
    }
}
