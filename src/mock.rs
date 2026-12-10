use json::Value;
use sdk::ports::{Chunks, Head, Headers, Http, Reply};
use sdk::provider::Access;
use sdk::{
    Block, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Kind, Model, Page,
    Provider, Refusal, Refused, Request, Role, Setting, State, StopReason, Turn, Usage,
};
use std::time::Duration;

pub const ID: &str = "mock";
pub const MODEL: &str = "mock:demo";
const SCHEME: &str = "mock://";

enum Part {
    Think(&'static str),
    Say(&'static str),
    Call(&'static str, &'static str),
}

type Reply1 = &'static [Part];

pub struct Scenario {
    pub name: &'static str,
    replies: &'static [Reply1],
}

pub const SCENARIOS: [Scenario; 6] = [
    Scenario {
        name: "edit",
        replies: &[
            &[
                Part::Think("The person wants to see an edit. I will create a small file first."),
                Part::Say("I will create a notes file, read it back and then change one line."),
                Part::Call(
                    "write_file",
                    r##"{"path":"beta-demo/notes.md","content":"# Notes\n\n- first line\n- second line\n"}"##,
                ),
            ],
            &[Part::Call("read_file", r#"{"path":"beta-demo/notes.md"}"#)],
            &[Part::Call(
                "edit_file",
                r#"{"path":"beta-demo/notes.md","old":"- first line","new":"- first line, edited by the agent"}"#,
            )],
            &[Part::Say(
                "Done: the file was created, read and edited. Every step went through the permission mode and the guardrails.",
            )],
        ],
    },
    Scenario {
        name: "tasks",
        replies: &[
            &[Part::Call(
                "todo_write",
                r#"{"todos":[{"content":"List the workspace","status":"in_progress"},{"content":"Search for TODO notes","status":"pending"},{"content":"Report","status":"pending"}]}"#,
            )],
            &[Part::Call("list_files", r#"{"folder":"."}"#)],
            &[Part::Call(
                "todo_write",
                r#"{"todos":[{"content":"List the workspace","status":"completed"},{"content":"Search for TODO notes","status":"in_progress"},{"content":"Report","status":"pending"}]}"#,
            )],
            &[Part::Call("grep", r#"{"pattern":"TODO"}"#)],
            &[Part::Call(
                "todo_write",
                r#"{"todos":[{"content":"List the workspace","status":"completed"},{"content":"Search for TODO notes","status":"completed"},{"content":"Report","status":"completed"}]}"#,
            )],
            &[Part::Say(
                "All three tasks are done: I listed the workspace and searched it for TODO notes.",
            )],
        ],
    },
    Scenario {
        name: "agents",
        replies: &[
            &[
                Part::Say("I will ask the explore agent to look around while I wait."),
                Part::Call(
                    "agent",
                    r#"{"agent":"explore","label":"Survey the workspace","prompt":"List the top level of the workspace and say what kind of project it is."}"#,
                ),
            ],
            &[Part::Say(
                "The explore agent reported back; its findings are above.",
            )],
        ],
    },
    Scenario {
        name: "question",
        replies: &[
            &[Part::Call(
                "ask_user",
                r#"{"question":"Which part should I explain first?","choices":[{"label":"Tools","description":"What the agent can do"},{"label":"Modes","description":"When it has to ask"},{"label":"Guardrails","description":"What it may never do"}]}"#,
            )],
            &[Part::Say(
                "Thanks. In a real session the model would continue from your choice.",
            )],
        ],
    },
    Scenario {
        name: "guardrails",
        replies: &[
            &[
                Part::Say("I will try a few things the guardrails should stop."),
                Part::Call("read_file", r#"{"path":"/etc/hosts"}"#),
            ],
            &[Part::Call("read_file", r#"{"path":".env"}"#)],
            &[Part::Call("bash", r#"{"command":"exit 3"}"#)],
            &[Part::Call("bash", r#"{"command":"exit 3"}"#)],
            &[Part::Say(
                "Four calls, four stops: outside the workspace, a credentials file, a failing command, and the same failing command again.",
            )],
        ],
    },
    Scenario {
        name: "background",
        replies: &[
            &[
                Part::Say("I will start a server, the way an agent checks a change."),
                Part::Call("bash", r#"{"command":"npm start"}"#),
            ],
            &[Part::Call("bash_background", r#"{"command":"npm start"}"#)],
            &[Part::Call("bash_output", r#"{"id":"bg_1"}"#)],
            &[Part::Call("bash_kill", r#"{"id":"bg_1"}"#)],
            &[Part::Say(
                "The server ran in the background, its output was read and it was stopped.",
            )],
        ],
    },
];

const HELPER: [Reply1; 2] = [
    &[Part::Call("list_files", r#"{"folder":"."}"#)],
    &[Part::Say(
        "The top level was listed. This is the mock model, so the summary stops here.",
    )],
];

const CHAT: &str = "This is the mock model: it runs the real loop, tools, modes and guardrails, but the words are scripted. \
Try /demo edit, /demo tasks, /demo agents, /demo question, /demo guardrails or /demo background, or connect a real provider with /connect.";

fn said(turn: &Turn) -> (String, usize) {
    let mut prompt = String::new();
    let mut step = 0;
    for message in turn
        .messages
        .iter()
        .filter(|message| message.role == Role::User)
    {
        match message.blocks.first() {
            Some(Block::Text(text)) => {
                prompt = text.to_lowercase();
                step = 0;
            }
            Some(Block::ToolResult { .. }) => step += 1,
            _ => {}
        }
    }
    (prompt, step)
}

fn reply(turn: &Turn) -> Reply1 {
    const DONE: Reply1 = &[Part::Say("Done.")];
    const TALK: Reply1 = &[Part::Say(CHAT)];
    const ASIDE: Reply1 = &[Part::Say(
        "A side answer from the mock model: a real model would answer here from the conversation so far, without tools and without adding to it.",
    )];
    let (prompt, step) = said(turn);
    if turn.tools.is_empty() {
        return ASIDE;
    }
    if !turn.tools.iter().any(|tool| tool.name == "agent") {
        return HELPER.get(step).copied().unwrap_or(DONE);
    }
    let word = |name: &str| {
        prompt
            .split(|letter: char| !letter.is_alphanumeric())
            .any(|word| word == name)
    };
    match SCENARIOS.iter().find(|scenario| word(scenario.name)) {
        Some(scenario) => scenario.replies.get(step).copied().unwrap_or(DONE),
        None if step == 0 => TALK,
        None => DONE,
    }
}

fn line(key: &str, value: Value) -> Value {
    Value::Object(vec![(key.to_string(), value)])
}

fn words(key: &str, text: &str, lines: &mut Vec<Value>) {
    for word in text.split_inclusive(' ') {
        lines.push(line(key, Value::String(word.to_string())));
    }
}

fn lines(turn: &Turn) -> Vec<Value> {
    let mut lines = Vec::new();
    for (at, part) in reply(turn).iter().enumerate() {
        match part {
            Part::Think(text) => words("thinking", text, &mut lines),
            Part::Say(text) => words("text", text, &mut lines),
            Part::Call(name, input) => lines.push(Value::Object(vec![
                ("call".to_string(), Value::String((*name).to_string())),
                (
                    "id".to_string(),
                    Value::String(format!("call-{}-{at}", turn.messages.len())),
                ),
                (
                    "input".to_string(),
                    json::parse(input).unwrap_or(Value::Null),
                ),
            ])),
        }
    }
    let output = lines.len() as f64;
    let input = (turn.system.len() / 4 + turn.messages.len() * 40) as f64;
    lines.push(line(
        "usage",
        Value::Array(vec![Value::Number(input), Value::Number(output)]),
    ));
    lines.push(line("done", Value::Bool(true)));
    lines
}

fn text_of(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn events(frame: &Frame) -> Vec<Event> {
    let Frame::Json(value) = frame else {
        return Vec::new();
    };
    if let Some(piece) = text_of(value, "text") {
        return vec![Event::Text(piece)];
    }
    if let Some(piece) = text_of(value, "thinking") {
        return vec![Event::Thinking(piece)];
    }
    if let Some(name) = text_of(value, "call") {
        let block = Block::ToolUse {
            id: text_of(value, "id").unwrap_or_default(),
            name,
            input: value.get("input").cloned().unwrap_or(Value::Null),
        };
        return vec![Event::Block(block), Event::Stop(StopReason::ToolUse)];
    }
    if let Some([input, output]) = value.get("usage").and_then(Value::as_array) {
        let count = |value: &Value| value.as_f64().map(|number| number as u64);
        return vec![Event::Usage(Usage {
            input: count(input),
            output: count(output),
            ..Usage::default()
        })];
    }
    vec![Event::Done]
}

pub struct Mock;

impl Provider for Mock {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Mock",
            label: "Mock model (scripted, no network)",
            access: Access::Key,
            rank: 99,
            window: 200_000,
            framing: Framing::Ndjson,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        &[]
    }

    fn base(&self, _ctx: &Ctx, _config: &Config) -> String {
        format!("{SCHEME}model")
    }

    fn headers(&self, _ctx: &Ctx, _config: &Config) -> Vec<(String, String)> {
        Vec::new()
    }

    fn encode(&self, _ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(Request {
            url: format!("{}/turn", input.base),
            headers: Vec::new(),
            body: line("lines", Value::Array(lines(input.turn))),
            state: State::new(()),
            framing: Framing::Ndjson,
        })
    }

    fn frame(
        &self,
        _state: &mut State,
        frames: &[Frame],
        _end: bool,
    ) -> Result<Vec<Event>, String> {
        Ok(frames.iter().flat_map(events).collect())
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        Refusal::new(
            Kind::Provider,
            format!("the mock model answered {}", refused.status),
        )
    }

    fn catalog(&self, _ctx: &Ctx, _config: &Config, _after: &str) -> Option<Call> {
        Some(Call {
            url: format!("{SCHEME}model/models"),
            headers: Vec::new(),
            body: None,
        })
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, _value: &Value) -> Result<Page, String> {
        Ok(Page {
            models: vec![Model::new(ID, "demo", "Mock demo")],
            next: None,
        })
    }
}

pub struct Offline<'a> {
    pub real: &'a dyn Http,
    pub pace: Duration,
}

impl Http for Offline<'_> {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        if !url.starts_with(SCHEME) {
            return self.real.post(url, headers, body);
        }
        Ok(Reply {
            status: 200,
            body: "{}".to_string(),
        })
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        if !url.starts_with(SCHEME) {
            return self.real.get(url, headers);
        }
        self.post(url, headers, "")
    }

    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        if !url.starts_with(SCHEME) {
            return self.real.stream(url, headers, body, chunks);
        }
        let head = Head {
            status: 200,
            headers: Vec::new(),
        };
        let body = json::parse(body)?;
        for line in body
            .get("lines")
            .and_then(Value::as_array)
            .unwrap_or_default()
        {
            std::thread::sleep(self.pace);
            if !chunks(&head, format!("{}\n", line.to_json()).as_bytes()) {
                break;
            }
        }
        Ok(head)
    }
}

#[cfg(test)]
mod tests {
    use super::SCENARIOS;

    #[test]
    fn every_scripted_call_is_valid_for_the_tool_it_names() {
        let tools = builtin::tools::all();
        let known = |name: &str| tools.iter().find(|tool| tool.name() == name);
        for scenario in &SCENARIOS {
            for part in scenario.replies.iter().flat_map(|reply| reply.iter()) {
                let super::Part::Call(name, input) = part else {
                    continue;
                };
                let input = json::parse(input).unwrap();
                match known(name) {
                    Some(tool) => tool.schema().validate(&input).unwrap(),
                    None => assert_eq!(*name, "agent"),
                }
            }
        }
    }
}
