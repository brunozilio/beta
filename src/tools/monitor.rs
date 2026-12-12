use super::args;
use crate::hooks::reminders::Monitor;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Reminder, Tool, ToolCtx};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const LONGEST_DESCRIPTION: usize = 80;
const DEFAULT_MS: usize = 300_000;
const SOCKET: &str = "node -e 'const ws = new WebSocket(process.env.MONITOR_URL, (process.env.MONITOR_PROTOCOLS || \"\").split(\",\").filter(Boolean)); ws.binaryType = \"arraybuffer\"; ws.onmessage = (event) => { const text = typeof event.data === \"string\" ? event.data : \"[binary frame, \" + event.data.byteLength + \" bytes]\"; console.log(text.includes(\"\\n\") ? JSON.stringify(text) : text); }; ws.onerror = (event) => console.log(\"[error] \" + (event.message || \"the socket failed\")); ws.onclose = (event) => { console.log(\"[closed \" + event.code + (event.reason ? \": \" + event.reason : \"\") + \"]\"); process.exit(0); };'";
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
            optional(
                "command",
                Schema::String,
                "Shell command or script whose output lines are the events; exit ends the watch",
            ),
            required(
                "description",
                Schema::String,
                "A few words saying what it watches, shown with each note",
            ),
            optional(
                "ws",
                Schema::Object(vec![
                    required("url", Schema::String, "ws:// or wss:// address to open"),
                    optional(
                        "protocols",
                        Schema::Array(Box::new(Schema::String)),
                        "Subprotocols to ask for",
                    ),
                ]),
                "WebSocket to open instead of a command: each text frame is an event (a frame of several lines arrives as one JSON string), a binary frame is reported as a placeholder line and the socket closing ends the watch",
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
        let description = args::filled(input, "description")?;
        let (command, socket) = source(input)?;
        let mark = super::coauthor::mark();
        let ms = args::count(input, "timeout_ms")?
            .unwrap_or(DEFAULT_MS)
            .clamp(1_000, LONGEST_MS);
        let mut env = vec![(mark.as_str(), "1")];
        env.extend(socket.iter().map(|(key, value)| (*key, value.as_str())));
        let id = ctx.shell.start_with(&command, ctx.root, &env)?;
        self.monitors
            .add(&id, description, ctx.clock.now_ms() + ms as i64);
        Ok(format!(
            "Monitoring {id}. Its new lines will reach you as notes; stop it with TaskStop when it is no longer needed."
        ))
    }
}

type Socket = Vec<(&'static str, String)>;

fn source(input: &Value) -> Result<(String, Socket), String> {
    let command = input
        .get("command")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty());
    match (command, input.get("ws")) {
        (Some(command), None) => Ok((command.to_string(), Vec::new())),
        (None, Some(ws)) => socket(ws),
        (Some(_), Some(_)) => Err("give command or ws, not both".to_string()),
        (None, None) => Err(
            "give command, a shell command whose lines are the events, or ws with a url"
                .to_string(),
        ),
    }
}

fn socket(ws: &Value) -> Result<(String, Socket), String> {
    let url = ws.get("url").and_then(Value::as_str).unwrap_or_default();
    if !(url.starts_with("ws://") || url.starts_with("wss://")) || url.contains(char::is_whitespace)
    {
        return Err(format!(
            "ws url {url:?} must start with ws:// or wss:// and hold no spaces"
        ));
    }
    let listed = ws
        .get("protocols")
        .and_then(Value::as_array)
        .unwrap_or_default();
    let token = |name: &&str| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+.^_`|~-".contains(c))
    };
    let protocols: Vec<&str> = listed.iter().filter_map(Value::as_str).collect();
    if let Some(bad) = protocols.iter().find(|name| !token(name)) {
        return Err(format!("{bad:?} is not a valid subprotocol name"));
    }
    let env = vec![
        ("MONITOR_URL", url.to_string()),
        ("MONITOR_PROTOCOLS", protocols.join(",")),
    ];
    Ok((SOCKET.to_string(), env))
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

    #[test]
    fn a_websocket_source_starts_a_listener_with_its_address() {
        let rig = Rig::default();
        let tool = MonitorTool {
            monitors: Monitors::default(),
        };
        let input = args(
            r#"{"ws":{"url":"wss://events.example.com/stream","protocols":["v1"]},"description":"deploy events"}"#,
        );
        assert!(
            tool.run(&rig.ctx(), &input)
                .unwrap()
                .starts_with("Monitoring bg_1.")
        );
        let started = rig.shell.started.lock().unwrap();
        assert!(
            started[0]
                .0
                .contains("new WebSocket(process.env.MONITOR_URL")
        );
        let marked = rig.shell.marked.lock().unwrap();
        assert!(marked[0].contains(&"MONITOR_URL=wss://events.example.com/stream".to_string()));
        assert!(marked[0].contains(&"MONITOR_PROTOCOLS=v1".to_string()));
        let bad = |input: &str| tool.run(&rig.ctx(), &args(input)).unwrap_err();
        assert!(bad(r#"{"ws":{"url":"http://x"},"description":"d"}"#).contains("ws://"));
        assert!(
            bad(r#"{"ws":{"url":"ws://x","protocols":["a b"]},"description":"d"}"#)
                .contains("subprotocol")
        );
        assert!(
            bad(r#"{"command":"ls","ws":{"url":"ws://x"},"description":"d"}"#).contains("not both")
        );
        assert!(bad(r#"{"description":"d"}"#).contains("give command"));
    }
}
