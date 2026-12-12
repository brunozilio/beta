use super::args;
use super::bash::{folder, folder_field};
use crate::hooks::reminders::Monitor;
use json::Value;
use json::schema::{Schema, required};
use sdk::{Reminder, Tool, ToolCtx};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const LONGEST_DESCRIPTION: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watch {
    pub id: String,
    pub description: String,
}

#[derive(Clone, Default)]
pub struct Monitors(Arc<Mutex<Vec<Watch>>>);

impl Monitors {
    fn held(&self) -> MutexGuard<'_, Vec<Watch>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn add(&self, id: &str, description: &str) {
        let description: String = description.chars().take(LONGEST_DESCRIPTION).collect();
        self.held().push(Watch {
            id: id.to_string(),
            description,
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
        "monitor"
    }

    fn description(&self) -> &'static str {
        "Start a command in the background and get each new line it prints as a note: with your next step, or by waking this session while it waits for the person. Use it to wait for an event (a log line, a build or deploy finishing, a file appearing) instead of polling. Every line reaches you, so print only the lines that matter (grep --line-buffered, a loop that prints once on change). Lines arrive at most every few seconds, up to 50 at a time. Stop it with bash_kill; do not read it with bash_output."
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
            folder_field(),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn edits(&self) -> bool {
        false
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "folder")
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let command = args::filled(input, "command")?;
        let description = args::filled(input, "description")?;
        let mark = super::coauthor::mark();
        let id = ctx
            .shell
            .start_with(command, &folder(ctx, input), &[(&mark, "1")])?;
        self.monitors.add(&id, description);
        Ok(format!(
            "Monitoring {id}. Its new lines will reach you as notes; stop it with bash_kill when it is no longer needed."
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
            r#"{"command":"tail -f app.log | grep --line-buffered ERROR","description":"errors in app.log","folder":"api"}"#,
        );
        let said = tool.run(&rig.ctx(), &input).unwrap();
        assert!(said.starts_with("Monitoring bg_1."));
        assert_eq!(
            monitors.watched(),
            [Watch {
                id: "bg_1".to_string(),
                description: "errors in app.log".to_string()
            }]
        );
        assert_eq!(tool.paths(&input), ["api"]);
        assert!(tool.run(&rig.ctx(), &args(r#"{"command":"ls"}"#)).is_err());
    }
}
