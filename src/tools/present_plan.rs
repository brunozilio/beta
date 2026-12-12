use super::args;
use json::Value;
use json::schema::{Schema, optional};
use sdk::{Past, Reminder, Tool, ToolCtx, Verdict};
use std::sync::{Arc, Mutex, PoisonError};

pub const PLANS: &str = ".agents/plans/";
const WRITERS: [&str; 2] = ["Write", "Edit"];
const UNWRITTEN: &str = "there is no plan to present: write the whole plan to .agents/plans/<a short name>.md with Write first, then call ExitPlanMode; or pass a document you wrote in plan";

#[derive(Clone, Default)]
pub struct Drafted(Arc<Mutex<Option<String>>>);

#[derive(Default)]
pub struct PresentPlan {
    drafted: Drafted,
}

pub struct PlanWatch {
    drafted: Drafted,
}

pub fn pair() -> (Box<dyn Tool>, Box<dyn Reminder>) {
    let drafted = Drafted::default();
    let tool = PresentPlan {
        drafted: drafted.clone(),
    };
    (Box::new(tool), Box::new(PlanWatch { drafted }))
}

impl Reminder for PlanWatch {
    fn name(&self) -> &'static str {
        "plans"
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, main: bool) -> Option<String> {
        if !main || !past.ok || !WRITERS.contains(&past.tool.as_str()) {
            return None;
        }
        let args = json::parse(&past.args).ok()?;
        let path = args.get("file_path").and_then(Value::as_str)?;
        let absolute = args::resolve(ctx.root, path);
        if absolute.contains(&format!("/{PLANS}")) {
            *self
                .drafted
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(absolute);
        }
        None
    }
}

const MOST: usize = 60_000;

impl Tool for PresentPlan {
    fn name(&self) -> &'static str {
        "ExitPlanMode"
    }

    fn description(&self) -> &'static str {
        "Use it when you have finished writing your plan in plan mode to the plan file (.agents/plans/<a short name>.md) and are ready for the person's approval: it takes no plan text, it shows them the plan file you wrote last, whole, in a panel over the conversation, and waits for their verdict: approved, or what to change. An approval moves you out of plan mode. Outside plan mode, pass a spec, an epic, a story, a task or test scenarios you wrote in plan, whole and in Markdown, to present it the same way. Use it instead of asking for approval in your reply or with AskUserQuestion, and ask the open questions with AskUserQuestion before it."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![optional(
            "plan",
            Schema::String,
            "A whole document to present in Markdown; leave it out to present the plan file you wrote",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let given = input
            .get("plan")
            .and_then(Value::as_str)
            .filter(|plan| !plan.trim().is_empty());
        let drafted = self
            .drafted
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let read = match (given, drafted) {
            (Some(plan), _) => plan.to_string(),
            (None, Some(path)) => ctx.files.read(&path)?,
            (None, None) => return Err(UNWRITTEN.to_string()),
        };
        let plan = read.as_str();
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
        let out = PresentPlan::default().run(&rig.ctx(), &args(PLAN)).unwrap();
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
        let out = PresentPlan::default().run(&rig.ctx(), &args(PLAN)).unwrap();
        assert!(out.contains("without permission prompts"), "{out}");
    }

    #[test]
    fn a_requested_change_comes_back_with_the_ask_to_present_again() {
        let rig = Rig::new().person_answers(picked("Split step 1"));
        let out = PresentPlan::default().run(&rig.ctx(), &args(PLAN)).unwrap();
        assert!(out.contains("Split step 1"), "{out}");
        assert!(out.contains("present it again with ExitPlanMode"), "{out}");
    }

    #[test]
    fn a_closed_plan_is_not_carried_out() {
        let rig = Rig::new().person_answers(None);
        let err = PresentPlan::default()
            .run(&rig.ctx(), &args(PLAN))
            .unwrap_err();
        assert!(err.contains("do not carry it out"), "{err}");
    }

    #[test]
    fn an_empty_or_huge_plan_is_refused_before_the_person_sees_it() {
        let rig = Rig::new();
        let empty = PresentPlan::default().run(&rig.ctx(), &args(r#"{"plan":" "}"#));
        assert!(
            empty
                .unwrap_err()
                .contains("write the whole plan to .agents/plans/")
        );
        let huge = format!(r#"{{"plan":"{}"}}"#, "x".repeat(MOST + 1));
        let err = PresentPlan::default()
            .run(&rig.ctx(), &args(&huge))
            .unwrap_err();
        assert!(err.contains("shorten it"), "{err}");
        assert!(rig.front.questions.lock().unwrap().is_empty());
    }

    #[test]
    fn with_no_plan_text_the_plan_file_written_last_is_presented() {
        let rig = Rig::new()
            .with_file("/work/.agents/plans/route.md", "# Route plan")
            .person_answers(picked(MANUAL));
        let (tool, watch) = pair();
        let past = sdk::Past {
            tool: "Write".to_string(),
            args: r#"{"file_path":".agents/plans/route.md"}"#.to_string(),
            ok: true,
        };
        assert_eq!(watch.after(&rig.ctx(), &past, true), None);
        let out = tool.run(&rig.ctx(), &args("{}")).unwrap();
        assert!(out.contains("approved the plan"));
        let asked = rig.front.questions.lock().unwrap().clone();
        assert!(asked[0].1.contains("# Route plan"), "{asked:?}");
    }
}
