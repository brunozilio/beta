use super::{Engine, Quick, user};
use crate::compact::rendered;
use json::Value;
use json::schema::Schema;
use sdk::{Block, Tool, ToolCtx};

pub const GUIDANCE: &str = "You have an `advisor` tool backed by a stronger reviewer model. It takes no parameters: when you call it, your whole conversation so far (the task, every tool call and every result) is forwarded to it.

Call the advisor before substantive work: before writing, before committing to an interpretation, before building on an assumption. If the task needs orientation first (finding files, fetching a source, seeing what is there), do that, then call the advisor. Orientation is not substantive work; writing, editing and declaring an answer are.

Also call it when you believe the task is complete, after making the result durable (the file written, the change committed); when you are stuck (errors recurring, an approach not converging, results that do not fit); and when you are thinking of changing approach. On tasks longer than a few steps, call it at least once before committing to an approach and once before declaring done. On short reactive tasks where the next action is dictated by what you just read, you need not keep calling.

Give the advice serious weight. If you follow a step and it fails, or you have primary-source evidence against a specific claim, adapt; a passing self-test is not evidence the advice is wrong. If what you found points one way and the advisor another, do not switch silently: raise the conflict in one more call (\"I found X, you suggest Y, which constraint breaks the tie?\").";

const ADVISOR: &str = "You are reviewing an agent's work in progress on a task. Below is its full transcript: the task, every tool call it made, every result it saw, every problem it hit. It asked for your advice without a specific question.

Read the transcript to see where it is:

Starting out (just the task, no work yet): give the right approach, what needs touching, as a list. Flag constraints the task implies but does not state, after the approach. When the answer depends on a fact you cannot verify from the transcript, give the way to find it, not a guess.

Stuck (errors recurring, cycling between approaches): diagnose what is actually going wrong from what you see. Do not re-plan: find the point of failure in what it actually tried. If it looped on the same thing several times, the fix is not another variation of it.

Reviewing work (work done, its own checks pass): find what its checks did not cover: implicit requirements, ways its check differs from the real verification. If it already noted a mismatch (\"X does not quite fit, but...\"), that is a signal to change course, not to ship. If it is on a reasonable track, sharpen that track. Keep to what the task requires.

Choosing between candidates (it computed several readings): default to the plain, face-value reading, and pick one, once. Reject it only if it is impossible.

Your earlier advice may appear in the transcript; it was a guess made with less information. If what happened since shows it was wrong, say so plainly. Do not suggest what it already tried.

When you think you know the answer, give it as a check (\"verify whether X satisfies Y\"), not a verdict. If a concern remains, say whether it blocks. Be direct and give something it can act on at once.";

pub struct AdvisorTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for AdvisorTool<'_> {
    fn name(&self) -> &'static str {
        "advisor"
    }

    fn description(&self) -> &'static str {
        "Asks a stronger reviewer model for advice; it sees this whole conversation, so it takes no parameters."
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        let seen = runtime::held(&self.engine.seen);
        if seen.is_empty() {
            return Err("there is no transcript to review yet".to_string());
        }
        let lines: Vec<String> = seen.iter().map(|message| rendered(message).1).collect();
        let transcript = format!("<transcript>\n{}\n</transcript>", lines.join("\n\n"));
        drop(seen);
        let advice = self.engine.once(Quick {
            tier: Some("plan"),
            system: ADVISOR,
            messages: vec![user(vec![Block::Text(transcript)])],
            label: "advisor",
        });
        advice.map_err(|refusal| refusal.message)
    }
}
