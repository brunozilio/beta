mod closing;
mod compacting;
mod prompting;

use crate::engine::Engine;
use crate::{Machine, Named, started};
use json::Value;
use sdk::{Config, EncodeInput, Frame, Model, Platform, Provider, State, Turn};
use std::collections::HashMap;
use std::io::pipe;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use testkit::{Bench, Lines};
use wire::codec::{Wire, get};
use wire::peer::{Answer, Asked, Fault, Handler, Party, Peer};
use wire::provider::Declared;

const TOOL_TURN: &str =
    "{\"call\":\"note\",\"id\":\"c1\",\"input\":{\"path\":\"a\"}}\n{\"done\":true}\n";
const DONE: &str = "{\"text\":\"done\"}\n{\"done\":true}\n";

#[derive(Default)]
pub(crate) struct Channel {
    bench: Bench,
    states: Mutex<HashMap<u64, State>>,
    heard: Mutex<Vec<String>>,
    block: bool,
    pause: Option<Pause>,
    gate: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
}

pub(crate) struct Pause {
    pub(crate) reached: Mutex<Sender<()>>,
    pub(crate) resume: Mutex<Receiver<()>>,
}

impl Pause {
    fn wait(&self) {
        let _ = self.reached.lock().unwrap().send(());
        let _ = self.resume.lock().unwrap().recv();
    }
}

impl Channel {
    pub(crate) fn pausing(pause: Pause) -> Channel {
        Channel {
            pause: Some(pause),
            ..Channel::default()
        }
    }

    pub(crate) fn heard(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }

    fn hook(&self, params: &Value) -> Answer {
        let event = params.get("event").and_then(Value::as_str).unwrap_or("");
        let input = params.get("input").cloned().unwrap_or(Value::Null);
        self.heard.lock().unwrap().push(format!("hook {event}"));
        Ok(match event {
            "PreToolUse" if self.block => json::parse("{\"block\":\"not today\"}").unwrap(),
            "PreToolUse" => {
                let tool = input.get("attempt").and_then(|a| a.get("tool")).cloned();
                assert_eq!(tool, Some(Value::String("note".into())));
                json::parse("{\"allow\":true,\"metadata\":{\"seen\":\"note\"}}").unwrap()
            }
            "Custom" | "Mode" => json::parse("{\"context\":\"moded\"}").unwrap(),
            "Compact" => json::parse(compacting::SUMMARY).unwrap(),
            "Idle" => json::parse(compacting::WAKE).unwrap(),
            _ => Value::Null,
        })
    }

    fn provider(&self, method: &str, params: &Value) -> Answer {
        let call = params.get("call").cloned().unwrap_or(Value::Null);
        let ctx = self.bench.ctx();
        match method {
            "base" => Ok(Value::String(Lines.base(&ctx, &Config::default()))),
            "headers" => Ok(Value::Array(Vec::new())),
            "catalog" => Ok(Value::Null),
            "finish" => Ok(vec![Model::new("lines", "m1", "m1")].put()),
            "encode" => self.encode(&call),
            "frame" => self.frame(&call),
            other => Err(Fault::from(format!("the test channel has no {other}"))),
        }
    }

    fn encode(&self, call: &Value) -> Answer {
        let turn: Turn = get(call, "turn")?;
        let config: Config = get(call, "config")?;
        let input = EncodeInput {
            turn: &turn,
            model: None,
            config: &config,
            base: "test://lines",
        };
        let request = Lines
            .encode(&self.bench.ctx(), &input)
            .map_err(|refusal| Fault::from(refusal.message))?;
        let mut states = self.states.lock().unwrap();
        let id = states.len() as u64 + 1;
        states.insert(id, request.state);
        Ok(json::parse(&format!(
            "{{\"url\":\"{}\",\"headers\":[],\"body\":{},\"state\":{id},\"framing\":\"ndjson\"}}",
            request.url,
            request.body.to_json()
        ))
        .unwrap())
    }

    fn frame(&self, call: &Value) -> Answer {
        let id: u64 = get(call, "state")?;
        let frames: Vec<Frame> = get(call, "frames")?;
        let mut states = self.states.lock().unwrap();
        let state = states.get_mut(&id).ok_or("no such state")?;
        Ok(Lines.frame(state, &frames, false)?.put())
    }
}

impl Handler for Channel {
    fn handle(&self, peer: &Arc<Peer>, asked: Asked<'_>) -> Answer {
        let params = asked.params;
        match asked.method {
            "hook.run" => self.hook(params),
            "credentials.get" => Ok(Config {
                api_key: "sk-test".into(),
                ..Config::default()
            }
            .put()),
            "credentials.put" => Ok(Value::Null),
            "approve" => Ok(Value::String("yes".into())),
            "tool.run" => {
                if let Some(pause) = &self.pause {
                    pause.wait();
                }
                let gate = self.gate.lock().unwrap().take();
                if let Some(gate) = gate {
                    let _ = gate.recv();
                }
                let ctx = params.get("ctx").cloned().unwrap_or(Value::Null);
                self.heard.lock().unwrap().push(prompting::told(&ctx));
                let said = peer.call("core.messages", Value::Null, Some(asked.id), &|_, _| {
                    Err(Fault::from("nothing"))
                })?;
                let count = said.as_array().map_or(0, |all| all.len());
                self.heard
                    .lock()
                    .unwrap()
                    .push(format!("tool saw {count} messages"));
                Ok(json::parse(
                    "{\"text\":\"noted\",\"metadata\":{\"seen\":\"note\",\"noted\":\"a\"}}",
                )
                .unwrap())
            }
            method => self.provider(method, params),
        }
    }

    fn notified(&self, method: &str, params: &Value) {
        if method == "session.event" {
            let event = params.get("event");
            let field = |name: &str| {
                event
                    .and_then(|e| e.get(name))
                    .and_then(Value::as_str)
                    .unwrap_or("")
            };
            let line = match field("type") {
                kind @ ("tool_call" | "tool_result") => format!("event {kind} {}", field("id")),
                kind => format!("event {kind}"),
            };
            self.heard.lock().unwrap().push(line);
        }
    }
}

pub(crate) struct Connected {
    pub(crate) peer: Arc<Peer>,
    pub(crate) channel: Arc<Channel>,
}

impl Connected {
    pub(crate) fn ask(&self, method: &str, params: &str) -> Answer {
        let params = json::parse(params).unwrap();
        self.peer
            .call(method, params, None, &|_, _| Err(Fault::from("nothing")))
    }
}

pub(crate) fn connect(channel: Channel) -> Connected {
    connect_to(channel).0
}

pub(crate) fn connect_to(channel: Channel) -> (Connected, Arc<Engine>) {
    let channel = Arc::new(channel);
    let (engine_reads, channel_writes) = pipe().unwrap();
    let (channel_reads, engine_writes) = pipe().unwrap();
    let bench = Arc::new(Bench::default());
    channel.bench.answer(200, &[TOOL_TURN]);
    channel.bench.answer(200, &[DONE]);
    let machine = Machine {
        http: Arc::new(Replaying(Arc::clone(&channel))),
        clock: bench.clone(),
        random: bench,
        platform: Platform {
            os: "linux".into(),
            arch: "x64".into(),
        },
        engine: Named {
            name: "demo".into(),
            version: "1.0.0".into(),
            build: "test".into(),
        },
        home: "/home".into(),
    };
    let (engine, served) = started(machine, Box::new(engine_reads), Box::new(engine_writes));
    let closing = Arc::clone(&engine);
    std::thread::spawn(move || {
        served.wait();
        closing.closed();
    });
    let party = Party::new("engine", "the engine", "start it again");
    let handler = Arc::clone(&channel) as Arc<dyn Handler>;
    let peer = Peer::start(
        party,
        Box::new(channel_reads),
        Box::new(channel_writes),
        handler,
    );
    (Connected { peer, channel }, engine)
}

struct Replaying(Arc<Channel>);

impl sdk::ports::Http for Replaying {
    fn post(
        &self,
        url: &str,
        headers: &sdk::ports::Headers,
        body: &str,
    ) -> Result<sdk::ports::Reply, String> {
        self.0.bench.post(url, headers, body)
    }

    fn get(&self, url: &str, headers: &sdk::ports::Headers) -> Result<sdk::ports::Reply, String> {
        self.0.bench.get(url, headers)
    }

    fn stream(
        &self,
        url: &str,
        headers: &sdk::ports::Headers,
        body: &str,
        chunks: sdk::ports::Chunks,
    ) -> Result<sdk::ports::Head, String> {
        self.0.bench.stream(url, headers, body, chunks)
    }
}

pub(crate) fn hello(connected: &Connected, listens: &str) {
    let said = connected
        .ask("hello", &format!("{{\"protocol\":2,\"client\":{{\"name\":\"test\",\"version\":\"1\"}},\"listens\":{listens}}}"))
        .unwrap();
    assert_eq!(said.get("protocol"), Some(&Value::Number(2.0)));
}

pub(crate) fn opening(resume: &str) -> String {
    let declared = Declared::of(&Lines).put().to_json();
    format!(
        "{{\"id\":\"s-1\",\"root\":\"/work\",\"attended\":true,\"resume\":{resume},\
         \"providers\":[{{\"declared\":{declared},\"settings\":[]}}],\
         \"agents\":[{{\"name\":\"main\",\"description\":\"Works\",\"instructions\":\"Help.\",\"model\":\"lines:m1\",\"effort\":\"low\",\"tools\":[\"note\"],\"skills\":null,\"subagents\":null}}],\
         \"tools\":[{{\"name\":\"note\",\"description\":\"Writes a note\",\"schema\":{{\"type\":\"object\",\"properties\":{{\"path\":{{\"type\":\"string\"}}}}}}}}],\
         \"hooks\":[{{\"id\":1,\"name\":\"guard\",\"event\":\"PreToolUse\"}},{{\"id\":2,\"name\":\"keep\",\"event\":\"MessagesAppended\"}},{{\"id\":3,\"name\":\"mode\",\"event\":\"Mode\"}}]}}"
    )
}

pub(crate) const LISTENS: &str = "[\"PreToolUse\",\"MessagesAppended\",\"Mode\"]";

#[test]
fn a_turn_streams_its_events_runs_the_tool_through_the_hook_and_answers_its_outcome() {
    let connected = connect(Channel::default());
    hello(&connected, LISTENS);
    let opened = connected.ask("session.open", &opening("null")).unwrap();
    assert_eq!(opened.get("id"), Some(&Value::String("s-1".into())));
    let outcome = connected
        .ask(
            "session.send",
            "{\"session\":\"s-1\",\"prompt\":{\"text\":\"note it\"}}",
        )
        .unwrap();
    assert_eq!(
        outcome.get("ended"),
        Some(&Value::String("done".into())),
        "{}",
        outcome.to_json()
    );
    assert_eq!(outcome.get("text"), Some(&Value::String("done".into())));
    let heard = connected.channel.heard();
    let at = |line: &str| {
        heard
            .iter()
            .position(|each| each == line)
            .unwrap_or_else(|| panic!("{line} in {heard:?}"))
    };
    assert!(at("event turn_start") < at("hook PreToolUse"));
    assert!(at("hook PreToolUse") < at("tool saw 2 messages"));
    assert!(at("event tool_call c1") < at("event tool_result c1"));
    assert!(at("event tool_result c1") < at("event turn_end"));
    assert!(heard.contains(&"hook MessagesAppended".to_string()));
    let metadata = connected
        .ask("session.metadata", "{\"session\":\"s-1\"}")
        .unwrap();
    assert_eq!(metadata.get("seen"), Some(&Value::String("note".into())));
    assert_eq!(metadata.get("noted"), Some(&Value::String("a".into())));
}

#[test]
fn a_blocking_hook_keeps_the_tool_from_running_and_the_model_reads_why() {
    let connected = connect(Channel {
        block: true,
        ..Channel::default()
    });
    hello(&connected, LISTENS);
    connected.ask("session.open", &opening("null")).unwrap();
    connected
        .ask(
            "session.send",
            "{\"session\":\"s-1\",\"prompt\":\"note it\"}",
        )
        .unwrap();
    assert!(
        !connected
            .channel
            .heard()
            .iter()
            .any(|line| line.starts_with("tool saw"))
    );
    let messages = connected
        .ask("session.messages", "{\"session\":\"s-1\"}")
        .unwrap();
    assert!(
        messages.to_json().contains("not today"),
        "{}",
        messages.to_json()
    );
}

#[test]
fn a_resumed_session_starts_from_the_conversation_the_channel_kept() {
    let connected = connect(Channel::default());
    hello(&connected, LISTENS);
    let kept = "{\"messages\":[{\"role\":\"user\",\"blocks\":[{\"type\":\"text\",\"text\":\"before\"}]},{\"role\":\"assistant\",\"blocks\":[{\"type\":\"text\",\"text\":\"ok\"}]}],\"metadata\":{\"mode\":\"plan\"}}";
    connected.ask("session.open", &opening(kept)).unwrap();
    let messages = connected
        .ask("session.messages", "{\"session\":\"s-1\"}")
        .unwrap();
    assert_eq!(messages.as_array().map(|all| all.len()), Some(2));
    let metadata = connected
        .ask("session.metadata", "{\"session\":\"s-1\"}")
        .unwrap();
    assert_eq!(metadata.get("mode"), Some(&Value::String("plan".into())));
}

#[test]
fn a_channel_event_fired_by_the_channel_reaches_its_hook_and_a_core_event_is_refused() {
    let connected = connect(Channel::default());
    hello(&connected, LISTENS);
    connected.ask("session.open", &opening("null")).unwrap();
    let answer = connected
        .ask(
            "session.fire",
            "{\"session\":\"s-1\",\"event\":\"Mode\",\"input\":\"plan\"}",
        )
        .unwrap();
    assert_eq!(answer.get("context"), Some(&Value::String("moded".into())));
    let refused = connected
        .ask(
            "session.fire",
            "{\"session\":\"s-1\",\"event\":\"PreToolUse\",\"input\":{}}",
        )
        .unwrap_err();
    assert!(
        refused.message.contains("the core fires itself"),
        "{}",
        refused.message
    );
}

#[test]
fn nothing_opens_before_hello_and_a_hook_on_an_unnamed_event_is_refused() {
    let connected = connect(Channel::default());
    let early = connected.ask("session.open", &opening("null")).unwrap_err();
    assert!(
        early.message.contains("say hello first"),
        "{}",
        early.message
    );
    hello(&connected, "[\"PreToolUse\"]");
    let unheard = connected.ask("session.open", &opening("null")).unwrap_err();
    assert!(
        unheard.message.contains("MessagesAppended"),
        "{}",
        unheard.message
    );
}

#[test]
fn a_channel_that_listens_to_any_event_may_hook_every_one() {
    let connected = connect(Channel::default());
    hello(&connected, "[\"*\"]");
    connected.ask("session.open", &opening("null")).unwrap();
}

#[test]
fn another_protocol_is_refused_naming_both() {
    let connected = connect(Channel::default());
    let refused = connected
        .ask("hello", "{\"protocol\":1,\"listens\":[]}")
        .unwrap_err();
    assert!(
        refused.message.contains("protocol 1"),
        "{}",
        refused.message
    );
    assert!(refused.message.contains("speaks 2"), "{}", refused.message);
}

#[test]
fn a_closed_session_answers_no_more_calls() {
    let connected = connect(Channel::default());
    hello(&connected, LISTENS);
    connected.ask("session.open", &opening("null")).unwrap();
    connected
        .ask("session.close", "{\"session\":\"s-1\"}")
        .unwrap();
    let gone = connected
        .ask("session.messages", "{\"session\":\"s-1\"}")
        .unwrap_err();
    assert!(gone.message.contains("no session s-1"), "{}", gone.message);
}

#[test]
fn an_assignment_runs_the_agent_apart_from_the_history_it_is_given_and_answers_its_report() {
    let connected = connect(Channel::default());
    hello(&connected, LISTENS);
    let opening = opening("null")
        .replace(
            "\"subagents\":null}]",
            "\"subagents\":[\"scout\"]},{\"name\":\"scout\",\"description\":\"Looks\",\"instructions\":\"Look.\",\"model\":null,\"effort\":null,\"tools\":[\"note\"],\"skills\":null,\"subagents\":null}]",
        );
    connected.ask("session.open", &opening).unwrap();
    let history = "[{\"role\":\"user\",\"blocks\":[{\"type\":\"text\",\"text\":\"before\"}]},{\"role\":\"assistant\",\"blocks\":[{\"type\":\"text\",\"text\":\"ok\"}]}]";
    let report = connected
        .ask(
            "session.assign",
            &format!("{{\"session\":\"s-1\",\"thread\":\"scout-4\",\"agent\":\"scout\",\"label\":\"Look\",\"prompt\":\"look\",\"history\":{history}}}"),
        )
        .unwrap();
    assert_eq!(report, Value::String("done".into()));
    let first = connected.channel.bench.requests().first().cloned().unwrap();
    assert!(first.contains("\"messages\":3"), "{first}");
    let heard = connected.channel.heard();
    assert!(
        heard.contains(&"event agent_start".to_string()),
        "{heard:?}"
    );
    assert!(
        heard.contains(&"tool saw 0 messages".to_string()),
        "{heard:?}"
    );
    let unknown = connected
        .ask(
            "session.assign",
            "{\"session\":\"s-1\",\"thread\":\"x-1\",\"agent\":\"nobody\",\"prompt\":\"look\"}",
        )
        .unwrap_err();
    assert!(unknown.message.contains("nobody"), "{}", unknown.message);
}
