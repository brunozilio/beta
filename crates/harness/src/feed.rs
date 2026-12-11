use crate::codec::{object, string, text};
use crate::log::valid;
use json::Value;
use sdk::Show;
use sdk::ports::Files;

const LONGEST_TEXT: usize = 4_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fed {
    Start {
        id: String,
        agent: String,
        label: String,
        prompt: String,
    },
    Step {
        id: String,
        step: String,
        tokens: u64,
    },
    Text {
        id: String,
        text: String,
    },
    Result {
        id: String,
        ok: bool,
        text: String,
    },
    Done {
        id: String,
        ok: bool,
    },
}

pub struct Feed<'a> {
    pub files: &'a dyn Files,
    pub home: &'a str,
}

fn short(text: &str) -> String {
    text.chars().take(LONGEST_TEXT).collect()
}

fn checked(name: &str) -> Result<&str, String> {
    match valid(name) {
        true => Ok(name),
        false => Err(format!("`{name}` is not a background task name")),
    }
}

fn encoded(event: &Show) -> Option<Value> {
    let fields = match event {
        Show::AgentStart {
            id,
            agent,
            label,
            args,
        } => vec![
            ("kind", string("start")),
            ("id", string(id)),
            ("agent", string(agent)),
            ("label", string(label)),
            ("prompt", string(&short(text(args, "prompt")))),
        ],
        Show::AgentStep {
            id, step, tokens, ..
        } => vec![
            ("kind", string("step")),
            ("id", string(id)),
            ("step", string(step)),
            ("tokens", Value::Number(*tokens as f64)),
        ],
        Show::AgentText { id, text } => vec![
            ("kind", string("text")),
            ("id", string(id)),
            ("text", string(&short(text))),
        ],
        Show::AgentResult { id, ok, text } => vec![
            ("kind", string("result")),
            ("id", string(id)),
            ("ok", Value::Bool(*ok)),
            ("text", string(&short(text))),
        ],
        Show::AgentDone { id, ok, .. } => vec![
            ("kind", string("done")),
            ("id", string(id)),
            ("ok", Value::Bool(*ok)),
        ],
        _ => return None,
    };
    Some(object(fields))
}

fn decoded(line: &str) -> Option<Fed> {
    let value = json::parse(line).ok()?;
    let id = text(&value, "id").to_string();
    let ok = matches!(value.get("ok"), Some(Value::Bool(true)));
    let said = |key: &str| text(&value, key).to_string();
    Some(match text(&value, "kind") {
        "start" => Fed::Start {
            id,
            agent: said("agent"),
            label: said("label"),
            prompt: said("prompt"),
        },
        "step" => Fed::Step {
            id,
            step: said("step"),
            tokens: value.get("tokens").and_then(Value::as_f64).unwrap_or(0.0) as u64,
        },
        "text" => Fed::Text {
            id,
            text: said("text"),
        },
        "result" => Fed::Result {
            id,
            ok,
            text: said("text"),
        },
        "done" => Fed::Done { id, ok },
        _ => return None,
    })
}

impl Feed<'_> {
    fn path(&self, task: &str) -> Result<String, String> {
        Ok(format!(
            "{}/agents/feed/{}.jsonl",
            self.home,
            checked(task)?
        ))
    }

    fn inbox(&self, task: &str) -> String {
        format!("{}/agents/heard/{task}", self.home)
    }

    pub fn record(&self, task: &str, event: &Show) -> Result<(), String> {
        let Some(line) = encoded(event) else {
            return Ok(());
        };
        self.files
            .append(&self.path(task)?, &format!("{}\n", line.to_json()))
    }

    pub fn read(&self, task: &str) -> Vec<Fed> {
        let read = self.path(task).and_then(|path| self.files.read(&path));
        read.map(|read| read.lines().filter_map(decoded).collect())
            .unwrap_or_default()
    }

    pub fn tell(&self, task: &str, text: &str, stamp: i64) -> Result<(), String> {
        let path = format!("{}/{stamp:020}.txt", self.inbox(checked(task)?));
        self.files.write(&path, text)
    }

    pub fn heard(&self, task: &str) -> Vec<String> {
        let Ok(task) = checked(task) else {
            return Vec::new();
        };
        let mut entries = self.files.list(&self.inbox(task)).unwrap_or_default();
        entries.retain(|entry| !entry.folder);
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        let take = |path: &str| {
            let read = self.files.read(path).ok();
            let _ = self.files.remove(path);
            read
        };
        entries
            .iter()
            .filter_map(|entry| take(&entry.path))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::Memory;

    #[test]
    fn what_a_background_agent_shows_is_read_back_by_its_parent_in_order() {
        let disk = Memory::default();
        let feed = Feed {
            files: &disk,
            home: "/home",
        };
        let args = object(vec![("prompt", string("find the proxy"))]);
        let events = [
            Show::AgentStart {
                id: "scout-1",
                agent: "scout",
                label: "Look",
                args: &args,
            },
            Show::AgentStep {
                id: "scout-1",
                label: "Look",
                tool: "grep",
                step: "grep proxy",
                tokens: 12,
            },
            Show::AgentResult {
                id: "scout-1",
                ok: true,
                text: "src/proxy.rs",
            },
            Show::AgentText {
                id: "scout-1",
                text: "Found it.",
            },
            Show::Note("not an agent event"),
            Show::AgentDone {
                id: "scout-1",
                label: "Look",
                ok: true,
                text: "report",
            },
        ];
        for event in &events {
            feed.record("scout-1-s1", event).unwrap();
        }
        let read = feed.read("scout-1-s1");
        let shown = format!("{read:?}");
        assert_eq!(read.len(), 5);
        for part in [
            "Start { id: \"scout-1\", agent: \"scout\", label: \"Look\", prompt: \"find the proxy\" }",
            "Step { id: \"scout-1\", step: \"grep proxy\", tokens: 12 }",
            "Result { id: \"scout-1\", ok: true, text: \"src/proxy.rs\" }",
            "Text { id: \"scout-1\", text: \"Found it.\" }",
            "Done { id: \"scout-1\", ok: true }",
        ] {
            assert!(shown.contains(part), "{part} missing in {shown}");
        }
        assert!(feed.read("other").is_empty());
        assert!(feed.record("../x", &events[0]).is_err());
    }

    #[test]
    fn what_the_person_tells_a_background_agent_is_heard_once_in_order() {
        let disk = Memory::default();
        let feed = Feed {
            files: &disk,
            home: "/home",
        };
        feed.tell("scout-1-s1", "second", 20).unwrap();
        feed.tell("scout-1-s1", "first", 10).unwrap();
        assert_eq!(feed.heard("scout-1-s1"), ["first", "second"]);
        assert!(feed.heard("scout-1-s1").is_empty());
        assert!(feed.tell("../x", "no", 1).is_err());
    }
}
