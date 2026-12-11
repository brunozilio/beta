use super::held;
use json::Value;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;

const CHANGES: [&str; 2] = ["edit_file", "write_file"];
const AGENT_TOOL: &str = "agent";
const REVIEWER: &str = "quality_reviewer";
const ENOUGH_FILES: usize = 3;

const UNREVIEWED: &str = "You changed {count} files in this message and no reviewer has read them. Before you reply, call the agent tool with quality_reviewer: give it the person's request as the spec and the files you changed (the diff, in a git checkout). Fix each must fix it reports that you confirm in the code, run the tests again, and name in your answer any finding you leave open.";

#[derive(Default)]
struct State {
    files: Vec<String>,
    reviewed: bool,
    reminded: bool,
}

#[derive(Default)]
pub struct Review {
    state: Mutex<State>,
}

fn changed_path(past: &Past) -> Option<String> {
    if !past.ok || !CHANGES.contains(&past.tool.as_str()) {
        return None;
    }
    let args = json::parse(&past.args).ok()?;
    args.get("path").and_then(Value::as_str).map(str::to_string)
}

fn asks_for_review(past: &Past) -> bool {
    past.tool == AGENT_TOOL
        && json::parse(&past.args)
            .ok()
            .and_then(|args| {
                args.get("agent")
                    .and_then(Value::as_str)
                    .map(|name| name == REVIEWER)
            })
            .unwrap_or(false)
}

impl Reminder for Review {
    fn begin(&self) {
        *held(&self.state) = State::default();
    }

    fn message(&self, _ctx: &ToolCtx, _first: bool) -> Option<String> {
        *held(&self.state) = State::default();
        None
    }

    fn after(&self, _ctx: &ToolCtx, past: &Past, main: bool) -> Option<String> {
        if !main {
            return None;
        }
        let mut state = held(&self.state);
        if asks_for_review(past) {
            state.reviewed = true;
        }
        if let Some(path) = changed_path(past).filter(|path| !state.files.contains(path)) {
            state.files.push(path);
        }
        None
    }

    fn stopping(&self, _ctx: &ToolCtx, _answer: &str) -> Option<String> {
        let mut state = held(&self.state);
        if state.reminded || state.reviewed || state.files.len() < ENOUGH_FILES {
            return None;
        }
        state.reminded = true;
        Some(UNREVIEWED.replace("{count}", &state.files.len().to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::Review;
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;

    fn wrote(review: &Review, bed: &Bed, path: &str) {
        let args = format!(r#"{{"path":"{path}","content":"x"}}"#);
        review.after(&bed.ctx(), &past("write_file", &args, true), true);
    }

    #[test]
    fn three_changed_files_without_a_reviewer_are_sent_back_once() {
        let bed = Bed::default();
        let review = Review::default();
        for path in ["src/app.js", "src/store.js", "test/app.test.js"] {
            wrote(&review, &bed, path);
        }
        let said = review.stopping(&bed.ctx(), "Done.").unwrap();
        assert!(said.contains("You changed 3 files"));
        assert!(said.contains("quality_reviewer"));
        assert_eq!(review.stopping(&bed.ctx(), "Done."), None);
    }

    #[test]
    fn the_same_file_changed_again_counts_once() {
        let bed = Bed::default();
        let review = Review::default();
        for path in ["src/app.js", "src/app.js", "src/store.js"] {
            wrote(&review, &bed, path);
        }
        assert_eq!(review.stopping(&bed.ctx(), "Done."), None);
    }

    #[test]
    fn a_review_by_the_quality_reviewer_settles_it() {
        let bed = Bed::default();
        let review = Review::default();
        for path in ["a.rs", "b.rs", "c.rs"] {
            wrote(&review, &bed, path);
        }
        let asked = r#"{"agent":"quality_reviewer","label":"review","prompt":"p"}"#;
        review.after(&bed.ctx(), &past("agent", asked, true), true);
        assert_eq!(review.stopping(&bed.ctx(), "Done."), None);
    }

    #[test]
    fn another_agent_and_failed_or_subagent_changes_do_not_count() {
        let bed = Bed::default();
        let review = Review::default();
        let other = r#"{"agent":"explore","label":"look","prompt":"p"}"#;
        review.after(&bed.ctx(), &past("agent", other, true), true);
        wrote(&review, &bed, "a.rs");
        wrote(&review, &bed, "b.rs");
        review.after(
            &bed.ctx(),
            &past("write_file", r#"{"path":"c.rs"}"#, false),
            true,
        );
        review.after(
            &bed.ctx(),
            &past("write_file", r#"{"path":"d.rs"}"#, true),
            false,
        );
        assert_eq!(review.stopping(&bed.ctx(), "Done."), None);
    }

    #[test]
    fn a_new_message_starts_the_count_again() {
        let bed = Bed::default();
        let review = Review::default();
        for path in ["a.rs", "b.rs", "c.rs"] {
            wrote(&review, &bed, path);
        }
        review.message(&bed.ctx(), false);
        assert_eq!(review.stopping(&bed.ctx(), "Done."), None);
    }
}
