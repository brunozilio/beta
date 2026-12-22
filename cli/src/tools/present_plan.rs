use super::args;
use super::review::{Verdict, review};
use crate::hooks::reminders::{AFTER, Group, Reminded, context, done};
use json::Value;
use json::schema::{Schema, optional};
use sdk::{Past, Tool, ToolCtx};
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

pub fn pair() -> (Box<dyn Tool>, Reminded) {
    let drafted = Drafted::default();
    let tool = PresentPlan {
        drafted: drafted.clone(),
    };
    (Box::new(tool), PlanWatch { drafted }.reminded())
}

impl PlanWatch {
    fn reminded(self) -> Reminded {
        Group::new("plans", self)
            .on(AFTER, |me, ctx, event| {
                context(me.after(ctx.tools, done(event)?.0, ctx.main))
            })
            .done()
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
        match review(ctx.front, &[(String::new(), plan.to_string())]) {
            Verdict::Bypass => Ok("The person approved the plan and chose to go on without permission prompts for the rest of the session. Carry it out.".into()),
            Verdict::Manual => Ok("The person approved the plan and will approve each edit. Carry it out.".into()),
            Verdict::Edited(plan) => Ok(format!(
                "The person changed the steps of the plan and approved it as it is below; they will approve each edit. Carry out this plan and not the one you presented: leave out what is no longer in it, follow its words where they differ and do not present it again.\n\n{plan}"
            )),
            Verdict::Change(asked) => Ok(format!(
                "The person did not approve the plan yet and asked for this change:\n{asked}\n\nRevise the plan and present it again with ExitPlanMode."
            )),
            Verdict::Dismissed => Err("the person closed the plan without approving it; do not carry it out, and wait for what they say next".into()),
        }
    }
}

#[cfg(test)]
mod tests;
