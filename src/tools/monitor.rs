use super::args;
use crate::hooks::reminders::Monitor;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Reminder, Tool, ToolCtx};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const LONGEST_DESCRIPTION: usize = 80;
const DEFAULT_MS: usize = 300_000;
const LONGEST_MS: usize = 1_800_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watch {
    pub id: String,
    pub description: String,
    pub until_ms: i64,
}

#[derive(Clone, Default)]
pub struct Monitors(Arc<Mutex<Vec<Watch>>>);

impl Monitors {
    fn held(&self) -> MutexGuard<'_, Vec<Watch>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn add(&self, id: &str, description: &str, until_ms: i64) {
        let description: String = description.chars().take(LONGEST_DESCRIPTION).collect();
        self.held().push(Watch {
            id: id.to_string(),
            description,
            until_ms,
        });
    }

    pub fn watched(&self) -> Vec<Watch> {
        self.held().clone()
    }

    pub fn forget(&self, id: &str) {
        self.held().retain(|watch| watch.id != id);
    }
}

pub struct MonitorTool {
    monitors: Monitors,
}

pub fn pair() -> (Box<dyn Tool>, Box<dyn Reminder>) {
    let monitors = Monitors::default();
    let tool = MonitorTool {
        monitors: monitors.clone(),
    };
    (Box::new(tool), Box::new(Monitor::new(monitors)))
}

impl Tool for MonitorTool {
    fn name(&self) -> &'static str {
        "Monitor"
    }

    fn description(&self) -> &'static str {
        "Start a command in the background and get each new line it prints as a note: with your next step, or by waking this session while it waits for the person. Use it to wait for an event (a log line, a build or deploy finishing, a file appearing) instead of polling. Every line reaches you, so print only the lines that matter (grep --line-buffered, a loop that prints once on change). Lines arrive at most every few seconds, up to 50 at a time. Every monitor expires after timeout_ms (default 5 minutes, at most 30): it is stopped and you get one note; start it again if you still need the watch. Stop it earlier with TaskStop; do not read it with TaskOutput. It runs in the project root: start the command with `cd <folder> &&` to run it elsewhere."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "command",
                Schema::String,
                "Shell command whose output lines are the events",
            ),
            required(
                "description",
                Schema::String,
                "A few words saying what it watches, shown with each note",
            ),
            optional(
                "timeout_ms",
                Schema::Integer,
                "Stop the monitor after this many milliseconds (default 300000, at most 1800000)",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn edits(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let command = args::filled(input, "command")?;
        let description = args::filled(input, "description")?;
        let mark = super::coauthor::mark();
        let ms = args::count(input, "timeout_ms")?
            .unwrap_or(DEFAULT_MS)
            .clamp(1_000, LONGEST_MS);
        let id = ctx.shell.start_with(command, ctx.root, &[(&mark, "1")])?;
        self.monitors
            .add(&id, description, ctx.clock.now_ms() + ms as i64);
        Ok(format!(
            "Monitoring {id}. Its new lines will reach you as notes; stop it with TaskStop when it is no longer needed."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::{Rig, args};

    #[test]
    fn a_monitor_starts_its_command_in_the_folder_and_is_watched() {
        let rig = Rig::default();
        let monitors = Monitors::default();
        let tool = MonitorTool {
            monitors: monitors.clone(),
        };
        let input = args(
            r#"{"command":"tail -f app.log | grep --line-buffered ERROR","description":"errors in app.log","timeout_ms":60000}"#,
        );
        let said = tool.run(&rig.ctx(), &input).unwrap();
        assert!(said.starts_with("Monitoring bg_1."));
        assert_eq!(
            monitors.watched(),
            [Watch {
                id: "bg_1".to_string(),
                description: "errors in app.log".to_string(),
                until_ms: testkit::NOW_MS + 60_000,
            }]
        );
        assert!(tool.run(&rig.ctx(), &args(r#"{"command":"ls"}"#)).is_err());
    }
}
